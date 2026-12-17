//! Finds every running `caffeinate` process, whoever started it.

use std::ffi::{c_char, c_int, c_void};
use std::mem::{MaybeUninit, size_of};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::args::{self, Invocation};

const PROCESS_NAME: &str = "caffeinate";

/// A running `caffeinate` process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proc {
    pub pid: i32,
    pub uid: u32,
    pub started: SystemTime,
    /// Name of the process that launched it (`tmux`, `zsh`, `Caffeinate`…).
    pub parent: Option<String>,
    pub parent_pid: i32,
    /// `None` when macOS hides its argv from us (another user's process).
    pub invocation: Option<Invocation>,
}

/// Every live `caffeinate` process, oldest first.
pub fn scan() -> Vec<Proc> {
    let mut found: Vec<Proc> = all_pids().into_iter().filter_map(read_caffeinate).collect();
    found.sort_by_key(|p| (p.started, p.pid));
    found
}

/// True while `proc` still names the same live process: guards against the
/// pid being reused between a scan and a stop.
pub fn is_alive(proc: &Proc) -> bool {
    read_caffeinate(proc.pid).is_some_and(|now| now.started == proc.started)
}

fn all_pids() -> Vec<c_int> {
    // SAFETY: a null buffer asks only for the current count.
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    if count <= 0 {
        return Vec::new();
    }
    // Leave room for processes spawned between the two calls.
    let mut pids: Vec<c_int> = vec![0; count as usize + 64];
    let bytes = (pids.len() * size_of::<c_int>()) as c_int;
    // SAFETY: the buffer holds `bytes` bytes of c_int.
    let filled = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast::<c_void>(), bytes) };
    pids.truncate(filled.max(0) as usize);
    pids.retain(|&pid| pid > 0);
    pids
}

fn read_caffeinate(pid: c_int) -> Option<Proc> {
    let info = bsd_info(pid)?;
    if info.pbi_status == libc::SZOMB || process_name(&info) != PROCESS_NAME {
        return None;
    }
    let started = UNIX_EPOCH + Duration::from_secs(info.pbi_start_tvsec) + Duration::from_micros(info.pbi_start_tvusec);
    let parent_pid = info.pbi_ppid as i32;
    Some(Proc {
        pid,
        uid: info.pbi_uid,
        started,
        parent: name_of(parent_pid),
        parent_pid,
        invocation: argv_of(pid).map(|argv| args::parse(&argv)),
    })
}

fn bsd_info(pid: c_int) -> Option<libc::proc_bsdinfo> {
    let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    let size = size_of::<libc::proc_bsdinfo>() as c_int;
    // SAFETY: `info` is a writable proc_bsdinfo of exactly `size` bytes.
    let got = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, info.as_mut_ptr().cast::<c_void>(), size) };
    // SAFETY: the kernel filled the whole struct when it returned `size`.
    (got == size).then(|| unsafe { info.assume_init() })
}

fn process_name(info: &libc::proc_bsdinfo) -> String {
    let name = c_chars_to_string(&info.pbi_name);
    if name.is_empty() { c_chars_to_string(&info.pbi_comm) } else { name }
}

fn c_chars_to_string(chars: &[c_char]) -> String {
    let bytes: Vec<u8> = chars.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn name_of(pid: c_int) -> Option<String> {
    if pid <= 0 {
        return None;
    }
    let mut buf = [0u8; 256];
    // SAFETY: `buf` is writable for its full length.
    let len = unsafe { libc::proc_name(pid, buf.as_mut_ptr().cast::<c_void>(), buf.len() as u32) };
    (len > 0).then(|| String::from_utf8_lossy(&buf[..len as usize]).into_owned())
}

fn argv_of(pid: c_int) -> Option<Vec<String>> {
    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut size: libc::size_t = 0;
    // SAFETY: first call with a null buffer only reports the needed size.
    let ok = unsafe { libc::sysctl(mib.as_mut_ptr(), 3, std::ptr::null_mut(), &mut size, std::ptr::null_mut(), 0) };
    if ok != 0 || size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size];
    // SAFETY: `buf` is writable for `size` bytes.
    let ok = unsafe {
        libc::sysctl(mib.as_mut_ptr(), 3, buf.as_mut_ptr().cast::<c_void>(), &mut size, std::ptr::null_mut(), 0)
    };
    if ok != 0 {
        return None;
    }
    parse_procargs(&buf[..size])
}

/// Decodes a `KERN_PROCARGS2` buffer: a native-endian `int argc`, the exec
/// path, NUL padding, then `argc` NUL-terminated arguments (env follows).
fn parse_procargs(buf: &[u8]) -> Option<Vec<String>> {
    let argc_bytes: [u8; 4] = buf.get(..4)?.try_into().ok()?;
    let argc = usize::try_from(i32::from_ne_bytes(argc_bytes)).ok()?;
    let after_argc = &buf[4..];
    let path_end = after_argc.iter().position(|&b| b == 0)?;
    let args_start = after_argc[path_end..].iter().position(|&b| b != 0)? + path_end;
    let mut words = after_argc[args_start..].split(|&b| b == 0);
    // Each argument must end in a NUL; a missing one means the buffer was cut short.
    let argv: Vec<String> =
        (0..argc).map_while(|_| words.next()).map(|w| String::from_utf8_lossy(w).into_owned()).collect();
    let complete = argv.len() == argc && words.next().is_some();
    complete.then_some(argv)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn procargs(argc: i32, path: &str, args: &[&str], env: &[&str]) -> Vec<u8> {
        let mut buf = argc.to_ne_bytes().to_vec();
        buf.extend_from_slice(path.as_bytes());
        buf.extend_from_slice(&[0, 0, 0]); // path terminator + alignment padding
        for s in args.iter().chain(env) {
            buf.extend_from_slice(s.as_bytes());
            buf.push(0);
        }
        buf
    }

    #[test]
    fn reads_argv_and_ignores_env() {
        let buf = procargs(3, "/usr/bin/caffeinate", &["caffeinate", "-d", "-t60"], &["HOME=/x"]);
        assert_eq!(parse_procargs(&buf), Some(vec!["caffeinate".into(), "-d".into(), "-t60".into()]));
    }

    #[test]
    fn rejects_truncated_buffers() {
        let buf = procargs(3, "/usr/bin/caffeinate", &["caffeinate"], &[]);
        assert_eq!(parse_procargs(&buf), None);
        assert_eq!(parse_procargs(&[1, 0]), None);
    }
}
