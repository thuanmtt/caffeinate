//! Starts and stops `caffeinate` processes.

use std::io;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::procs::{self, Proc};

const CAFFEINATE: &str = "/usr/bin/caffeinate";

/// Why a process could not be stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopError {
    /// It belongs to another user (often root); stopping it needs admin rights.
    NotYours,
    /// macOS refused the signal.
    Denied,
}

/// Starts `caffeinate <args> -w <this app's pid>` and returns its pid.
/// `-w` ties it to this app, so it stops when the app quits or crashes.
pub fn start(args: &[String]) -> io::Result<i32> {
    let mut child = Command::new(CAFFEINATE)
        .args(args)
        .arg("-w")
        .arg(std::process::id().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let pid = child.id() as i32;
    // Reap it when it exits so it never lingers as a zombie.
    std::thread::spawn(move || child.wait());
    Ok(pid)
}

pub fn is_mine(proc: &Proc) -> bool {
    // SAFETY: getuid has no preconditions.
    proc.uid == unsafe { libc::getuid() }
}

/// Sends SIGTERM, which caffeinate handles by releasing its assertions.
/// A process that already exited counts as stopped.
pub fn stop(proc: &Proc) -> Result<(), StopError> {
    if !is_mine(proc) {
        return Err(StopError::NotYours);
    }
    if !procs::is_alive(proc) {
        return Ok(());
    }
    // SAFETY: plain kill(2) on a pid we just confirmed is this caffeinate.
    if unsafe { libc::kill(proc.pid, libc::SIGTERM) } == 0 {
        wait_until_gone(proc);
        return Ok(());
    }
    match io::Error::last_os_error().raw_os_error() {
        Some(libc::ESRCH) => Ok(()),
        _ => Err(StopError::Denied),
    }
}

/// caffeinate exits within milliseconds of SIGTERM; waiting briefly means the
/// refresh right after a stop no longer shows it, so a quick second click
/// starts caffeinate instead of "stopping" the same process again.
fn wait_until_gone(proc: &Proc) {
    for _ in 0..50 {
        if !procs::is_alive(proc) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Stops every `caffeinate` this user owns; returns the ones that failed.
pub fn stop_all_mine(procs: &[Proc]) -> Vec<(Proc, StopError)> {
    procs.iter().filter(|p| is_mine(p)).filter_map(|p| stop(p).err().map(|e| (p.clone(), e))).collect()
}
