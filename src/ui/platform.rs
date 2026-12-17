//! Thin wrappers over macOS services: stored settings, language, login item, alerts.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, msg_send};
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSApplication, NSTextField};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSArray, NSBundle, NSGlobalDomain, NSPoint, NSProcessInfo, NSRect,
    NSSize, NSString, NSUserDefaults,
};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

use caffeinate::i18n::{Lang, Msg, tr};
use caffeinate::settings::{AUTO_OFF_MAX_MINUTES, Kind, Settings};

const KEY_KINDS: &str = "keepAwakeKinds";
const KEY_AUTO_OFF: &str = "autoOffMinutes";
/// The app's own `AppleLanguages` is the language macOS uses for it: the same key
/// System Settings → Language & Region → Applications writes, so both stay in step.
const KEY_LANGUAGES: &str = "AppleLanguages";

/// The language to show: the one picked in the app, else the Mac's.
pub fn lang() -> Lang {
    chosen_lang().unwrap_or_else(system_lang)
}

/// The language picked in the app; `None` = follow macOS.
pub fn chosen_lang() -> Option<Lang> {
    let domain =
        NSBundle::mainBundle().bundleIdentifier().unwrap_or_else(|| NSProcessInfo::processInfo().processName());
    languages_in(&domain).map(|tags| Lang::detect(&tags))
}

/// The Mac's own language, ignoring any choice made for this app.
fn system_lang() -> Lang {
    // SAFETY: NSGlobalDomain is an immutable string constant.
    let tags = languages_in(unsafe { NSGlobalDomain }).unwrap_or_default();
    Lang::detect(&tags)
}

pub fn save_lang(choice: Option<Lang>) {
    let defaults = NSUserDefaults::standardUserDefaults();
    let key = NSString::from_str(KEY_LANGUAGES);
    match choice {
        Some(lang) => {
            let tags = NSArray::from_retained_slice(&[NSString::from_str(lang.code())]);
            // SAFETY: an array of strings is a valid property-list value.
            unsafe { defaults.setObject_forKey(Some(&tags), &key) };
        }
        None => defaults.removeObjectForKey(&key),
    }
}

fn languages_in(domain: &NSString) -> Option<Vec<String>> {
    let stored = NSUserDefaults::standardUserDefaults().persistentDomainForName(domain)?;
    let tags = stored.objectForKey(&NSString::from_str(KEY_LANGUAGES))?.downcast::<NSArray>().ok()?;
    Some(tags.iter().filter_map(|t| t.downcast::<NSString>().ok()).map(|t| t.to_string()).collect())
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

/// Whether macOS opened the app at login rather than the user. Read it only in
/// applicationDidFinishLaunching, while the launch's "open application" event is current.
pub fn launched_at_login() -> bool {
    const OPEN_APPLICATION: u32 = u32::from_be_bytes(*b"oapp");
    const PROP_DATA: u32 = u32::from_be_bytes(*b"prdt");
    const LAUNCHED_AS_LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");
    let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else { return false };
    // SAFETY: Apple event descriptors answer `eventID` with a FourCharCode and
    // `paramDescriptorForKeyword:` with a descriptor or nil. Called directly because
    // the typed bindings need the objc2-core-services crate.
    let (id, prop): (u32, Option<Retained<NSAppleEventDescriptor>>) =
        unsafe { (msg_send![&event, eventID], msg_send![&event, paramDescriptorForKeyword: PROP_DATA]) };
    id == OPEN_APPLICATION && prop.is_some_and(|d| d.enumCodeValue() == LAUNCHED_AS_LOGIN_ITEM)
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
