//! What the menu bar shows, derived only from the processes that are running.

use std::time::{Duration, SystemTime};

use crate::procs::Proc;

/// Whether the Mac is being kept awake by any `caffeinate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Off,
    On(Until),
}

/// When the last running `caffeinate` lets go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Until {
    /// At least one runs until someone stops it.
    Stopped,
    At(SystemTime),
}

/// When this process exits on its own (`-t`), or `None` if it runs until stopped.
/// A process whose argv we cannot read is treated as running until stopped.
pub fn ends_at(proc: &Proc) -> Option<SystemTime> {
    let secs = proc.invocation.as_ref()?.timeout_secs?;
    Some(proc.started + Duration::from_secs(secs))
}

pub fn status(procs: &[Proc]) -> Status {
    if procs.is_empty() {
        return Status::Off;
    }
    let ends: Option<Vec<SystemTime>> = procs.iter().map(ends_at).collect();
    match ends.and_then(|e| e.into_iter().max()) {
        Some(last) => Status::On(Until::At(last)),
        None => Status::On(Until::Stopped),
    }
}

/// Time left until `at`, never negative.
pub fn remaining(at: SystemTime, now: SystemTime) -> Duration {
    at.duration_since(now).unwrap_or_default()
}

/// `1:05:09` / `5:09`, for countdowns and running times.
pub fn clock(d: Duration) -> String {
    let total = d.as_secs();
    let (h, m, s) = (total / 3600, total % 3600 / 60, total % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// `1:05` (h:mm) once past an hour, else `5:09` (m:ss): short enough for the menu bar.
pub fn clock_short(d: Duration) -> String {
    let total = d.as_secs();
    let (h, m, s) = (total / 3600, total % 3600 / 60, total % 60);
    if h > 0 { format!("{h}:{m:02}") } else { format!("{m}:{s:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::{Assertions, Invocation};

    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    fn proc(started: u64, timeout: Option<u64>, readable: bool) -> Proc {
        Proc {
            pid: 1,
            uid: 501,
            started: at(started),
            parent: None,
            parent_pid: 1,
            invocation: readable.then_some(Invocation {
                assertions: Assertions { display: true, ..Default::default() },
                timeout_secs: timeout,
                utility: None,
            }),
        }
    }

    #[test]
    fn status_follows_the_processes() {
        assert_eq!(status(&[]), Status::Off);
        assert_eq!(status(&[proc(100, None, true)]), Status::On(Until::Stopped));
        assert_eq!(status(&[proc(100, Some(60), true)]), Status::On(Until::At(at(160))));
        // The Mac stays awake until the last one ends.
        assert_eq!(status(&[proc(100, Some(60), true), proc(100, Some(600), true)]), Status::On(Until::At(at(700))));
        // One open-ended process keeps it awake indefinitely.
        assert_eq!(status(&[proc(100, Some(60), true), proc(0, None, true)]), Status::On(Until::Stopped));
        // Unreadable argv (another user's process) cannot promise an end.
        assert_eq!(status(&[proc(100, Some(60), true), proc(0, None, false)]), Status::On(Until::Stopped));
    }

    #[test]
    fn remaining_never_goes_negative() {
        assert_eq!(remaining(at(160), at(100)), Duration::from_secs(60));
        assert_eq!(remaining(at(100), at(160)), Duration::ZERO);
    }

    #[test]
    fn clocks() {
        assert_eq!(clock(Duration::from_secs(9)), "0:09");
        assert_eq!(clock(Duration::from_secs(309)), "5:09");
        assert_eq!(clock(Duration::from_secs(3909)), "1:05:09");
        assert_eq!(clock_short(Duration::from_secs(309)), "5:09");
        assert_eq!(clock_short(Duration::from_secs(3909)), "1:05");
    }
}
