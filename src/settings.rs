//! What the app starts `caffeinate` with.

use crate::args::Assertions;

/// The four sleep kinds the user can pick (caffeinate's `-d -i -m -s`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Display,
    Idle,
    Disk,
    System,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Display, Kind::Idle, Kind::Disk, Kind::System];

    pub fn flag(self) -> &'static str {
        match self {
            Kind::Display => "-d",
            Kind::Idle => "-i",
            Kind::Disk => "-m",
            Kind::System => "-s",
        }
    }
}

/// Auto-off presets, in minutes.
pub const AUTO_OFF_PRESETS: [u32; 6] = [15, 30, 60, 120, 240, 480];
/// Longest custom auto-off: 7 days.
pub const AUTO_OFF_MAX_MINUTES: u32 = 7 * 24 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    keep: Assertions,
    /// `None` = stays on until turned off.
    pub auto_off_minutes: Option<u32>,
}

impl Default for Settings {
    /// Same as `caffeinate -dims`.
    fn default() -> Self {
        let keep = Assertions { display: true, idle: true, disk: true, system: true, user: false };
        Settings { keep, auto_off_minutes: None }
    }
}

impl Settings {
    /// Builds settings from stored values; falls back to `-i` (caffeinate's
    /// own default) when nothing is picked, and drops out-of-range timers.
    pub fn new(kinds: &[Kind], auto_off_minutes: Option<u32>) -> Self {
        let keep = kinds.iter().fold(Assertions::default(), |a, &k| with(a, k, true));
        let keep = if keep == Assertions::default() { with(keep, Kind::Idle, true) } else { keep };
        let auto_off_minutes = auto_off_minutes.filter(|m| (1..=AUTO_OFF_MAX_MINUTES).contains(m));
        Settings { keep, auto_off_minutes }
    }

    pub fn keeps(&self, kind: Kind) -> bool {
        match kind {
            Kind::Display => self.keep.display,
            Kind::Idle => self.keep.idle,
            Kind::Disk => self.keep.disk,
            Kind::System => self.keep.system,
        }
    }

    pub fn kinds(&self) -> Vec<Kind> {
        Kind::ALL.into_iter().filter(|&k| self.keeps(k)).collect()
    }

    /// The last picked kind cannot be switched off: caffeinate always holds something.
    pub fn can_toggle(&self, kind: Kind) -> bool {
        !self.keeps(kind) || self.kinds().len() > 1
    }

    pub fn toggled(&self, kind: Kind) -> Settings {
        if !self.can_toggle(kind) {
            return *self;
        }
        Settings { keep: with(self.keep, kind, !self.keeps(kind)), ..*self }
    }

    pub fn with_auto_off(&self, minutes: Option<u32>) -> Settings {
        Settings::new(&self.kinds(), minutes)
    }

    /// Arguments for `caffeinate`; `timeout_secs` overrides the auto-off timer.
    pub fn caffeinate_args(&self, timeout_secs: Option<u64>) -> Vec<String> {
        let timeout = timeout_secs.or(self.auto_off_minutes.map(|m| u64::from(m) * 60));
        let flag = vec![self.keep.to_flag()];
        match timeout {
            Some(secs) => [flag, vec!["-t".into(), secs.to_string()]].concat(),
            None => flag,
        }
    }
}

fn with(a: Assertions, kind: Kind, on: bool) -> Assertions {
    match kind {
        Kind::Display => Assertions { display: on, ..a },
        Kind::Idle => Assertions { idle: on, ..a },
        Kind::Disk => Assertions { disk: on, ..a },
        Kind::System => Assertions { system: on, ..a },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_matches_caffeinate_dims() {
        assert_eq!(Settings::default().caffeinate_args(None), vec!["-dims"]);
    }

    #[test]
    fn auto_off_becomes_a_timeout() {
        let s = Settings::new(&[Kind::Display], Some(15));
        assert_eq!(s.caffeinate_args(None), vec!["-d", "-t", "900"]);
        assert_eq!(s.caffeinate_args(Some(42)), vec!["-d", "-t", "42"]);
    }

    #[test]
    fn last_kind_cannot_be_switched_off() {
        let s = Settings::new(&[Kind::Display], None);
        assert!(!s.can_toggle(Kind::Display));
        assert_eq!(s.toggled(Kind::Display), s);
        let both = s.toggled(Kind::Idle);
        assert_eq!(both.kinds(), vec![Kind::Display, Kind::Idle]);
        assert_eq!(both.toggled(Kind::Display).kinds(), vec![Kind::Idle]);
    }

    #[test]
    fn stored_values_are_cleaned_up() {
        assert_eq!(Settings::new(&[], None).kinds(), vec![Kind::Idle]);
        assert_eq!(Settings::new(&[Kind::Disk], Some(0)).auto_off_minutes, None);
        assert_eq!(Settings::new(&[Kind::Disk], Some(AUTO_OFF_MAX_MINUTES + 1)).auto_off_minutes, None);
        assert_eq!(Settings::new(&[Kind::Disk], Some(90)).auto_off_minutes, Some(90));
    }
}
