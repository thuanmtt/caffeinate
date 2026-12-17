//! Vietnamese and English UI text: the language picked in the app, else the Mac's preferred one.

use std::time::Duration;

use crate::settings::Kind;
use crate::state::clock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Vi,
    En,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Vi];

    /// The first preferred language the app has, else English. Skipping the others is what
    /// macOS does for AppKit's own text (About's "Version"), so both always agree.
    pub fn detect(preferred: &[String]) -> Lang {
        preferred
            .iter()
            .find_map(|tag| {
                let base = tag.split(['-', '_']).next()?;
                Lang::ALL.into_iter().find(|lang| lang.code() == base)
            })
            .unwrap_or(Lang::En)
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Vi => "vi",
        }
    }

    /// Each language in its own words, so it can be found whichever one is showing.
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Vi => "Tiếng Việt",
        }
    }
}

/// Every piece of text the app shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    StatusOff,
    StatusOn,
    StatusOnLeft(Duration),
    TurnOn,
    TurnOff,
    TurnOffHint,
    Running,
    NoneRunning,
    /// One process row: flags, who started it, how long it has run, time left.
    ProcRow {
        command: String,
        source: Source,
        running: Duration,
        left: Option<Duration>,
    },
    NeedsAdmin,
    ClickToStop,
    Stop,
    PreventSleep,
    KindLabel(Kind),
    AutoOff,
    AutoOffIs(Option<u32>),
    Never,
    Minutes(u32),
    Custom,
    CustomTitle,
    CustomInfo,
    CustomInvalid,
    SetTimer,
    Cancel,
    ShowWindow,
    OpenAtLogin,
    Language,
    /// The "follow the system" choice in the language menu.
    SystemLanguage,
    About,
    ReportIssue,
    Quit,
    Close,
    StartFailed(String),
    StopNotYours(i32),
    StopDenied(i32),
    LoginNeedsApproval,
    LoginFailed(String),
    Ok,
}

/// Who launched a process, as shown in its row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    ThisApp,
    Parent(String),
    Unknown,
}

pub fn tr(lang: Lang, msg: &Msg) -> String {
    match lang {
        Lang::Vi => vi(msg),
        Lang::En => en(msg),
    }
}

fn vi(msg: &Msg) -> String {
    match msg {
        Msg::StatusOff => "Máy có thể ngủ bình thường".into(),
        Msg::StatusOn => "Đang giữ máy thức".into(),
        Msg::StatusOnLeft(d) => format!("Đang giữ máy thức · còn {}", clock(*d)),
        Msg::TurnOn => "Giữ máy thức".into(),
        Msg::TurnOff => "Dừng giữ máy thức".into(),
        Msg::TurnOffHint => "Dừng sẽ tắt mọi caffeinate của bạn, kể cả cái chạy trong Terminal.".into(),
        Msg::Running => "Đang chạy".into(),
        Msg::NoneRunning => "Không có caffeinate nào đang chạy".into(),
        Msg::ProcRow { command, source, running, left } => {
            let from = match source {
                Source::ThisApp => "từ app này".to_string(),
                Source::Parent(name) => format!("từ {name}"),
                Source::Unknown => "không rõ nguồn".to_string(),
            };
            let time = match left {
                Some(l) => format!("còn {}", clock(*l)),
                None => format!("đã chạy {}", clock(*running)),
            };
            format!("{command} — {from}, {time}")
        }
        Msg::NeedsAdmin => "cần quyền quản trị".into(),
        Msg::ClickToStop => "Bấm để dừng".into(),
        Msg::Stop => "Dừng".into(),
        Msg::PreventSleep => "Khi bật, ngăn ngủ:".into(),
        Msg::KindLabel(k) => format!(
            "{} ({})",
            match k {
                Kind::Display => "Màn hình",
                Kind::Idle => "Hệ thống khi rảnh",
                Kind::Disk => "Ổ đĩa",
                Kind::System => "Hệ thống khi cắm sạc",
            },
            k.flag()
        ),
        Msg::AutoOff => "Tự tắt sau".into(),
        Msg::AutoOffIs(m) => format!("Tự tắt sau: {}", m.map_or("không".into(), |m| vi(&Msg::Minutes(m)))),
        Msg::Never => "Không tự tắt".into(),
        Msg::Minutes(m) => match (m / 60, m % 60) {
            (0, min) => format!("{min} phút"),
            (h, 0) => format!("{h} giờ"),
            (h, min) => format!("{h} giờ {min} phút"),
        },
        Msg::Custom => "Tuỳ chỉnh…".into(),
        Msg::CustomTitle => "Tự tắt sau bao lâu?".into(),
        Msg::CustomInfo => "Nhập số phút, từ 1 đến 10080 (7 ngày).".into(),
        Msg::CustomInvalid => "Số phút phải là số nguyên từ 1 đến 10080.".into(),
        Msg::SetTimer => "Đặt giờ".into(),
        Msg::Cancel => "Huỷ".into(),
        Msg::ShowWindow => "Mở cửa sổ Caffeinate…".into(),
        Msg::OpenAtLogin => "Mở cùng máy".into(),
        Msg::Language => "Ngôn ngữ".into(),
        Msg::SystemLanguage => "Theo hệ thống".into(),
        Msg::About => "Giới thiệu Caffeinate".into(),
        Msg::ReportIssue => "Báo lỗi".into(),
        Msg::Quit => "Thoát Caffeinate".into(),
        Msg::Close => "Đóng".into(),
        Msg::StartFailed(e) => {
            format!("Không bật được caffeinate: {e}. Thử lại, hoặc chạy caffeinate trong Terminal để xem lỗi.")
        }
        Msg::StopNotYours(pid) => format!(
            "Không dừng được caffeinate {pid} vì nó thuộc tài khoản khác. Dừng trong Terminal bằng: sudo kill {pid}"
        ),
        Msg::StopDenied(pid) => format!("macOS không cho dừng caffeinate {pid}. Thử lại sau giây lát."),
        Msg::LoginNeedsApproval => {
            "Bật Caffeinate trong Cài đặt hệ thống → Cài đặt chung → Mục đăng nhập để app mở cùng máy.".into()
        }
        Msg::LoginFailed(e) => {
            format!("Không đổi được Mở cùng máy: {e}. Kiểm tra app đã nằm trong thư mục Applications rồi thử lại.")
        }
        Msg::Ok => "OK".into(),
    }
}

fn en(msg: &Msg) -> String {
    match msg {
        Msg::StatusOff => "Your Mac can sleep as usual".into(),
        Msg::StatusOn => "Keeping your Mac awake".into(),
        Msg::StatusOnLeft(d) => format!("Keeping your Mac awake · {} left", clock(*d)),
        Msg::TurnOn => "Keep Mac awake".into(),
        Msg::TurnOff => "Stop keeping awake".into(),
        Msg::TurnOffHint => "Stopping ends all your caffeinate processes, including ones in Terminal.".into(),
        Msg::Running => "Running".into(),
        Msg::NoneRunning => "No caffeinate running".into(),
        Msg::ProcRow { command, source, running, left } => {
            let from = match source {
                Source::ThisApp => "from this app".to_string(),
                Source::Parent(name) => format!("from {name}"),
                Source::Unknown => "unknown source".to_string(),
            };
            let time = match left {
                Some(l) => format!("{} left", clock(*l)),
                None => format!("running {}", clock(*running)),
            };
            format!("{command} — {from}, {time}")
        }
        Msg::NeedsAdmin => "needs admin".into(),
        Msg::ClickToStop => "Click to stop".into(),
        Msg::Stop => "Stop".into(),
        Msg::PreventSleep => "When on, prevent sleep of:".into(),
        Msg::KindLabel(k) => format!(
            "{} ({})",
            match k {
                Kind::Display => "Display",
                Kind::Idle => "System when idle",
                Kind::Disk => "Disk",
                Kind::System => "System on power adapter",
            },
            k.flag()
        ),
        Msg::AutoOff => "Turn off after".into(),
        Msg::AutoOffIs(m) => format!("Turn off after: {}", m.map_or("never".into(), |m| en(&Msg::Minutes(m)))),
        Msg::Never => "Never".into(),
        Msg::Minutes(m) => {
            let unit = |n: u32, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
            match (m / 60, m % 60) {
                (0, min) => unit(min, "minute"),
                (h, 0) => unit(h, "hour"),
                (h, min) => format!("{} {}", unit(h, "hour"), unit(min, "minute")),
            }
        }
        Msg::Custom => "Custom…".into(),
        Msg::CustomTitle => "Turn off after how long?".into(),
        Msg::CustomInfo => "Enter minutes, from 1 to 10,080 (7 days).".into(),
        Msg::CustomInvalid => "Enter a whole number of minutes from 1 to 10,080.".into(),
        Msg::SetTimer => "Set timer".into(),
        Msg::Cancel => "Cancel".into(),
        Msg::ShowWindow => "Open Caffeinate window…".into(),
        Msg::OpenAtLogin => "Open at login".into(),
        Msg::Language => "Language".into(),
        Msg::SystemLanguage => "Same as system".into(),
        Msg::About => "About Caffeinate".into(),
        Msg::ReportIssue => "Report an issue".into(),
        Msg::Quit => "Quit Caffeinate".into(),
        Msg::Close => "Close".into(),
        Msg::StartFailed(e) => {
            format!("Couldn't start caffeinate: {e}. Try again, or run caffeinate in Terminal to see why.")
        }
        Msg::StopNotYours(pid) => format!(
            "Couldn't stop caffeinate {pid} because another account owns it. Stop it in Terminal with: sudo kill {pid}"
        ),
        Msg::StopDenied(pid) => format!("macOS wouldn't stop caffeinate {pid}. Try again in a moment."),
        Msg::LoginNeedsApproval => {
            "Turn on Caffeinate in System Settings → General → Login Items so it opens at login.".into()
        }
        Msg::LoginFailed(e) => {
            format!("Couldn't change Open at login: {e}. Check that the app is in Applications, then try again.")
        }
        Msg::Ok => "OK".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_first_preferred_language_the_app_has_like_macos() {
        let langs = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(Lang::detect(&langs(&["vi-VN", "en-US"])), Lang::Vi);
        assert_eq!(Lang::detect(&langs(&["en-US", "vi-VN"])), Lang::En);
        // Languages the app lacks are skipped, as macOS does for the About panel's own text.
        assert_eq!(Lang::detect(&langs(&["fr-FR", "vi-VN"])), Lang::Vi);
        assert_eq!(Lang::detect(&langs(&["ja-JP", "en-GB", "vi"])), Lang::En);
        assert_eq!(Lang::detect(&langs(&["zh-Hans-CN"])), Lang::En);
        assert_eq!(Lang::detect(&[]), Lang::En);
    }

    #[test]
    fn a_saved_choice_reads_back_as_itself() {
        for lang in Lang::ALL {
            assert_eq!(Lang::detect(&[lang.code().to_string()]), lang);
        }
    }

    #[test]
    fn durations_read_naturally() {
        let cases = [
            (15, "15 phút", "15 minutes"),
            (60, "1 giờ", "1 hour"),
            (90, "1 giờ 30 phút", "1 hour 30 minutes"),
            (120, "2 giờ", "2 hours"),
            (1, "1 phút", "1 minute"),
        ];
        for (m, v, e) in cases {
            assert_eq!(tr(Lang::Vi, &Msg::Minutes(m)), v);
            assert_eq!(tr(Lang::En, &Msg::Minutes(m)), e);
        }
    }
}
