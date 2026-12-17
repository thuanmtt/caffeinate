//! Runs the real /usr/bin/caffeinate: the app must see a process it did not
//! keep any memory of, read its flags, and stop it.

use std::thread::sleep;
use std::time::Duration;

use caffeinate::{control, procs, state};

fn wait_until(mut done: impl FnMut() -> bool) -> bool {
    (0..50).any(|_| {
        let ok = done();
        if !ok {
            sleep(Duration::from_millis(100));
        }
        ok
    })
}

#[test]
fn sees_reads_and_stops_a_real_caffeinate() {
    let pid = control::start(&["-dm".into(), "-t".into(), "300".into()]).expect("start caffeinate");

    let mut found = None;
    assert!(wait_until(|| {
        found = procs::scan().into_iter().find(|p| p.pid == pid);
        found.is_some()
    }));
    let proc = found.unwrap();
    assert_eq!(proc.parent_pid, std::process::id() as i32);
    let inv = proc.invocation.as_ref().expect("own process argv is readable");
    assert!(inv.assertions.display && inv.assertions.disk && !inv.assertions.idle);
    assert_eq!(inv.timeout_secs, Some(300));
    assert!(matches!(state::status(std::slice::from_ref(&proc)), state::Status::On(state::Until::At(_))));

    control::stop(&proc).expect("stop own caffeinate");
    // Gone as soon as stop returns, so the UI's refresh right after a click
    // no longer shows it and a second click starts instead of stopping again.
    assert!(procs::scan().iter().all(|p| p.pid != pid));
    // Stopping something already gone is not an error.
    assert_eq!(control::stop(&proc), Ok(()));
}
