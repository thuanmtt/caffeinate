//! Reads a `caffeinate(8)` command line into what it keeps awake.

/// The sleep kinds a `caffeinate` process holds off (its `-d -i -m -s -u` flags).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Assertions {
    pub display: bool,
    pub idle: bool,
    pub disk: bool,
    pub system: bool,
    pub user: bool,
}

impl Assertions {
    fn is_empty(self) -> bool {
        !(self.display || self.idle || self.disk || self.system || self.user)
    }

    /// The flags as `caffeinate` takes them, e.g. `-dims`.
    pub fn to_flag(self) -> String {
        let letters: String =
            [(self.display, 'd'), (self.idle, 'i'), (self.disk, 'm'), (self.system, 's'), (self.user, 'u')]
                .iter()
                .filter(|(on, _)| *on)
                .map(|(_, c)| *c)
                .collect();
        format!("-{letters}")
    }
}

/// One parsed `caffeinate` command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    pub assertions: Assertions,
    /// `-t`: seconds until caffeinate exits on its own. `None` = runs until stopped.
    pub timeout_secs: Option<u64>,
    /// The command caffeinate runs and waits for (`caffeinate make`), if any.
    pub utility: Option<String>,
}

/// Default `-u` timeout when `-t` is not given (caffeinate(8)).
const USER_ACTIVE_DEFAULT_SECS: u64 = 5;

/// Parses argv the way caffeinate's getopt does: clustered flags (`-dims`),
/// `-t 60` or `-t60`, options stop at `--` or the first non-option word.
/// `argv[0]` is the program name and is skipped.
pub fn parse(argv: &[String]) -> Invocation {
    let mut assertions = Assertions::default();
    let mut timeout_secs = None;
    let mut rest = argv.iter().skip(1).peekable();
    let mut utility = None;

    while let Some(word) = rest.next() {
        if word == "--" {
            utility = rest.next().cloned();
            break;
        }
        let Some(cluster) = word.strip_prefix('-').filter(|c| !c.is_empty()) else {
            utility = Some(word.clone());
            break;
        };
        for (i, flag) in cluster.char_indices() {
            match flag {
                'd' => assertions.display = true,
                'i' => assertions.idle = true,
                'm' => assertions.disk = true,
                's' => assertions.system = true,
                'u' => assertions.user = true,
                't' | 'w' => {
                    let inline = &cluster[i + 1..];
                    let value = if inline.is_empty() { rest.next().cloned() } else { Some(inline.to_string()) };
                    if flag == 't' {
                        timeout_secs = value.and_then(|v| v.parse().ok());
                    }
                    break;
                }
                _ => {}
            }
        }
    }

    if assertions.is_empty() {
        assertions.idle = true;
    }
    if utility.is_some() {
        // caffeinate(8): -t is ignored when a utility is given.
        timeout_secs = None;
    } else if assertions.user && timeout_secs.is_none() {
        timeout_secs = Some(USER_ACTIVE_DEFAULT_SECS);
    }
    Invocation { assertions, timeout_secs, utility }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    fn flags(d: bool, i: bool, m: bool, s: bool, u: bool) -> Assertions {
        Assertions { display: d, idle: i, disk: m, system: s, user: u }
    }

    #[test]
    fn parses_command_lines_like_caffeinate_does() {
        let cases = [
            // (command line, assertions, timeout, utility)
            ("caffeinate", flags(false, true, false, false, false), None, None),
            ("caffeinate -d", flags(true, false, false, false, false), None, None),
            ("caffeinate -dims", flags(true, true, true, true, false), None, None),
            ("caffeinate -d -i", flags(true, true, false, false, false), None, None),
            ("caffeinate -d -t 3600", flags(true, false, false, false, false), Some(3600), None),
            ("caffeinate -dt3600", flags(true, false, false, false, false), Some(3600), None),
            ("caffeinate -di -t 60 -w 123", flags(true, true, false, false, false), Some(60), None),
            ("caffeinate -w 123", flags(false, true, false, false, false), None, None),
            ("caffeinate -u", flags(false, false, false, false, true), Some(5), None),
            ("caffeinate -i make -j8", flags(false, true, false, false, false), None, Some("make")),
            ("caffeinate -t 60 make", flags(false, true, false, false, false), None, Some("make")),
            ("caffeinate -- -weird", flags(false, true, false, false, false), None, Some("-weird")),
            ("caffeinate -t abc", flags(false, true, false, false, false), None, None),
        ];
        for (line, assertions, timeout, utility) in cases {
            let got = parse(&argv(line));
            assert_eq!(got.assertions, assertions, "{line}");
            assert_eq!(got.timeout_secs, timeout, "{line}");
            assert_eq!(got.utility.as_deref(), utility, "{line}");
        }
    }

    #[test]
    fn flag_round_trips_through_parse() {
        let a = flags(true, false, true, false, false);
        assert_eq!(a.to_flag(), "-dm");
        assert_eq!(parse(&argv(&format!("caffeinate {}", a.to_flag()))).assertions, a);
    }
}
