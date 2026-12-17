//! Thin wrappers over macOS services: stored settings, language, login item, alerts.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSApplication, NSTextField};
use objc2_foundation::{NSLocale, NSPoint, NSRect, NSSize, NSString, NSUserDefaults};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

use caffeinate::i18n::{Lang, Msg, tr};
use caffeinate::settings::{AUTO_OFF_MAX_MINUTES, Kind, Settings};

const KEY_KINDS: &str = "keepAwakeKinds";
const KEY_AUTO_OFF: &str = "autoOffMinutes";

pub fn lang() -> Lang {
    let preferred: Vec<String> = NSLocale::preferredLanguages().iter().map(|s| s.to_string()).collect();
    Lang::detect(&preferred)
}

pub fn load_settings() -> Settings {
    let defaults = NSUserDefaults::standardUserDefaults();
    let Some(stored) = defaults.stringForKey(&NSString::from_str(KEY_KINDS)) else {
        return Settings::default();
    };
    let stored = stored.to_string();
    let kinds: Vec<Kind> = Kind::ALL.into_iter().filter(|k| stored.contains(&k.flag()[1..])).collect();
    let minutes = defaults.integerForKey(&NSString::from_str(KEY_AUTO_OFF));
    Settings::new(&kinds, u32::try_from(minutes).ok())
}

pub fn save_settings(settings: &Settings) {
    let defaults = NSUserDefaults::standardUserDefaults();
    let letters: String = settings.kinds().iter().map(|k| &k.flag()[1..]).collect();
    // SAFETY: NSString is a valid property-list value.
    unsafe { defaults.setObject_forKey(Some(&NSString::from_str(&letters)), &NSString::from_str(KEY_KINDS)) };
    let minutes = settings.auto_off_minutes.map_or(0, |m| m as isize);
    defaults.setInteger_forKey(minutes, &NSString::from_str(KEY_AUTO_OFF));
}

pub fn opens_at_login() -> bool {
    // SAFETY: plain property reads on the shared service object.
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}

/// Flips "Open at login" and tells the user when macOS needs them to approve it.
pub fn toggle_open_at_login(lang: Lang, mtm: MainThreadMarker) {
    // SAFETY: SMAppService calls take no pointers and report failure via NSError.
    unsafe {
        let service = SMAppService::mainAppService();
        let result = if service.status() == SMAppServiceStatus::Enabled {
            service.unregisterAndReturnError()
        } else {
            service.registerAndReturnError()
        };
        if let Err(error) = result {
            show_message(lang, &tr(lang, &Msg::LoginFailed(error.localizedDescription().to_string())), mtm);
        } else if service.status() == SMAppServiceStatus::RequiresApproval {
            show_message(lang, &tr(lang, &Msg::LoginNeedsApproval), mtm);
            SMAppService::openSystemSettingsLoginItems();
        }
    }
}

fn bring_to_front(mtm: MainThreadMarker) {
    // `activate()` needs macOS 14; this app supports 13.
    #[allow(deprecated)]
    NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
}

pub fn show_message(lang: Lang, text: &str, mtm: MainThreadMarker) {
    bring_to_front(mtm);
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(text));
    alert.addButtonWithTitle(&NSString::from_str(&tr(lang, &Msg::Ok)));
    alert.runModal();
}

/// Asks for a custom auto-off in minutes. `None` = cancelled or invalid
/// (an invalid entry has already been explained to the user).
pub fn ask_auto_off_minutes(lang: Lang, current: Option<u32>, mtm: MainThreadMarker) -> Option<u32> {
    bring_to_front(mtm);
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(&tr(lang, &Msg::CustomTitle)));
    alert.setInformativeText(&NSString::from_str(&tr(lang, &Msg::CustomInfo)));
    alert.addButtonWithTitle(&NSString::from_str(&tr(lang, &Msg::SetTimer)));
    alert.addButtonWithTitle(&NSString::from_str(&tr(lang, &Msg::Cancel)));

    let field = text_field(mtm);
    field.setStringValue(&NSString::from_str(&current.unwrap_or(60).to_string()));
    alert.setAccessoryView(Some(&field));
    alert.window().setInitialFirstResponder(Some(&field));

    if alert.runModal() != NSAlertFirstButtonReturn {
        return None;
    }
    let minutes = field.stringValue().to_string().trim().parse::<u32>().ok();
    let valid = minutes.filter(|m| (1..=AUTO_OFF_MAX_MINUTES).contains(m));
    if valid.is_none() {
        show_message(lang, &tr(lang, &Msg::CustomInvalid), mtm);
    }
    valid
}

fn text_field(mtm: MainThreadMarker) -> Retained<NSTextField> {
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(220.0, 24.0));
    NSTextField::initWithFrame(NSTextField::alloc(mtm), frame)
}
