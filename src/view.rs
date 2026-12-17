//! Turns the running processes into the text the menu bar, menu and window show.

use std::time::SystemTime;

use crate::i18n::{Lang, Msg, Source, tr};
use crate::procs::Proc;
use crate::state::{self, Status, Until};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcRow {
    pub pid: i32,
    pub label: String,
    /// False for another account's process: shown, but cannot be stopped from here.
    pub can_stop: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub on: bool,
    /// Full sentence for the menu header, window and tooltip.
    pub status_line: String,
    /// Countdown beside the cup, only while every process has an end time.
    pub countdown: Option<String>,
    pub toggle_label: String,
    pub rows: Vec<ProcRow>,
}

/// Who is asking: this app's pid (to label its own processes) and user id.
#[derive(Debug, Clone, Copy)]
pub struct Viewer {
    pub pid: i32,
    pub uid: u32,
}

pub fn build(lang: Lang, procs: &[Proc], viewer: Viewer, now: SystemTime) -> View {
    let status = state::status(procs);
    let (status_line, countdown) = match status {
        Status::Off => (tr(lang, &Msg::StatusOff), None),
        Status::On(Until::Stopped) => (tr(lang, &Msg::StatusOn), None),
        Status::On(Until::At(at)) => {
            let left = state::remaining(at, now);
            (tr(lang, &Msg::StatusOnLeft(left)), Some(state::clock_short(left)))
        }
    };
    let on = status != Status::Off;
    View {
        on,
        status_line,
        countdown,
        toggle_label: tr(lang, if on { &Msg::TurnOff } else { &Msg::TurnOn }),
        rows: procs.iter().map(|p| row(lang, p, viewer, now)).collect(),
    }
}

fn row(lang: Lang, proc: &Proc, viewer: Viewer, now: SystemTime) -> ProcRow {
    let can_stop = proc.uid == viewer.uid;
    let label = tr(
        lang,
        &Msg::ProcRow {
            command: command(proc),
            source: source(proc, viewer),
            running: now.duration_since(proc.started).unwrap_or_default(),
            left: state::ends_at(proc).map(|at| state::remaining(at, now)),
        },
    );
    let label = if can_stop { label } else { format!("{label} ({})", tr(lang, &Msg::NeedsAdmin)) };
    ProcRow { pid: proc.pid, label, can_stop }
}

/// `caffeinate -d`, `caffeinate -i make`: what the user would have typed,
/// minus the `-t`/`-w` plumbing shown elsewhere in the row.
fn command(proc: &Proc) -> String {
    match &proc.invocation {
        None => "caffeinate".into(),
        Some(inv) => {
            let base = format!("caffeinate {}", inv.assertions.to_flag());
            inv.utility.as_ref().map_or(base.clone(), |u| format!("{base} {u}"))
        }
    }
}

fn source(proc: &Proc, viewer: Viewer) -> Source {
    if proc.parent_pid == viewer.pid {
        return Source::ThisApp;
    }
    proc.parent.clone().map_or(Source::Unknown, Source::Parent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::{Assertions, Invocation};
    use std::time::{Duration, UNIX_EPOCH};

    const ME: Viewer = Viewer { pid: 500, uid: 501 };

    fn at(secs: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(secs)
    }

    fn proc(pid: i32, uid: u32, parent: (i32, &str), timeout: Option<u64>) -> Proc {
        Proc {
            pid,
            uid,
            started: at(1000),
            parent: Some(parent.1.into()),
            parent_pid: parent.0,
            invocation: Some(Invocation {
                assertions: Assertions { display: true, ..Default::default() },
                timeout_secs: timeout,
                utility: None,
            }),
        }
    }

    #[test]
    fn terminal_caffeinate_fills_the_cup() {
        // The bug in the original app: a caffeinate started from tmux went unseen.
        let v = build(Lang::En, &[proc(93422, 501, (93421, "tmux"), None)], ME, at(1000 + 3661));
        assert!(v.on);
        assert_eq!(v.status_line, "Keeping your Mac awake");
        assert_eq!(v.countdown, None);
        assert_eq!(v.toggle_label, "Stop keeping awake");
        assert_eq!(v.rows[0].label, "caffeinate -d — from tmux, running 1:01:01");
        assert!(v.rows[0].can_stop);
    }

    #[test]
    fn own_timed_process_shows_a_countdown() {
        let v = build(Lang::Vi, &[proc(7, 501, (500, "Caffeinate"), Some(600))], ME, at(1100));
        assert_eq!(v.countdown.as_deref(), Some("8:20"));
        assert_eq!(v.status_line, "Đang giữ máy thức · còn 8:20");
        assert_eq!(v.rows[0].label, "caffeinate -d — từ app này, còn 8:20");
    }

    #[test]
    fn another_accounts_process_is_shown_but_not_stoppable() {
        let v = build(Lang::En, &[proc(9, 0, (1, "launchd"), None)], ME, at(1000));
        assert!(!v.rows[0].can_stop);
        assert!(v.rows[0].label.ends_with("(needs admin)"));
    }

    #[test]
    fn nothing_running_is_off() {
        let v = build(Lang::En, &[], ME, at(0));
        assert!(!v.on);
        assert_eq!(v.toggle_label, "Keep Mac awake");
        assert!(v.rows.is_empty());
    }
}
