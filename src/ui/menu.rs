//! The right-click menu on the cup, and the app's main menu (for ⌘Q / ⌘W in the window).

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{NSControlStateValueOff, NSControlStateValueOn, NSMenu, NSMenuItem};
use objc2_foundation::NSString;

use caffeinate::i18n::{Lang, Msg, tr};
use caffeinate::settings::{AUTO_OFF_PRESETS, Kind, Settings};
use caffeinate::view::View;

use super::app::TAG_CUSTOM;

pub struct StatusMenu {
    pub menu: Retained<NSMenu>,
    /// First row; its title is updated every second while the menu is open.
    pub header: Retained<NSMenuItem>,
}

pub fn status_menu(
    lang: Lang,
    chosen: Option<Lang>,
    view: &View,
    settings: &Settings,
    opens_at_login: bool,
    target: &AnyObject,
    mtm: MainThreadMarker,
) -> StatusMenu {
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    let add = |title: &str, action: Option<Sel>| add_item(&menu, title, action, target, mtm);

    let header = add(&view.status_line, None);
    add(&view.toggle_label, Some(sel!(toggleAwake:)));
    menu.addItem(&NSMenuItem::separatorItem(mtm));

    if view.rows.is_empty() {
        add(&tr(lang, &Msg::NoneRunning), None);
    } else {
        add(&tr(lang, &Msg::Running), None);
        let tip = NSString::from_str(&tr(lang, &Msg::ClickToStop));
        for row in &view.rows {
            let item = add(&row.label, Some(sel!(stopProc:)));
            item.setTag(row.pid as isize);
            item.setIndentationLevel(1);
            item.setEnabled(row.can_stop);
            if row.can_stop {
                item.setToolTip(Some(&tip));
            }
        }
    }
    menu.addItem(&NSMenuItem::separatorItem(mtm));

    add(&tr(lang, &Msg::PreventSleep), None);
    for (i, kind) in Kind::ALL.into_iter().enumerate() {
        let item = add(&tr(lang, &Msg::KindLabel(kind)), Some(sel!(toggleKind:)));
        item.setTag(i as isize);
        item.setIndentationLevel(1);
        item.setState(on_off(settings.keeps(kind)));
        item.setEnabled(settings.can_toggle(kind));
    }
    let auto_off = add(&tr(lang, &Msg::AutoOffIs(settings.auto_off_minutes)), None);
    auto_off.setSubmenu(Some(&auto_off_menu(lang, settings.auto_off_minutes, target, mtm)));
    auto_off.setEnabled(true);
    menu.addItem(&NSMenuItem::separatorItem(mtm));

    add(&tr(lang, &Msg::ShowWindow), Some(sel!(showPanel:)));
    add(&tr(lang, &Msg::OpenAtLogin), Some(sel!(toggleLogin:))).setState(on_off(opens_at_login));
    let language = add(&tr(lang, &Msg::Language), None);
    language.setSubmenu(Some(&language_menu(lang, chosen, target, mtm)));
    language.setEnabled(true);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add(&tr(lang, &Msg::About), Some(sel!(showAbout:)));
    let quit = add(&tr(lang, &Msg::Quit), Some(sel!(terminate:)));
    quit.setKeyEquivalent(&NSString::from_str("q"));
    // SAFETY: NSApp answers terminate:, and lives for the whole process.
    unsafe { quit.setTarget(Some(objc2_app_kit::NSApplication::sharedApplication(mtm).as_ref())) };

    StatusMenu { menu, header }
}

/// Never / presets / Custom…, each tagged with its minutes (0 = never, -1 = custom).
/// Used by the status menu's submenu and the window's pop-up button.
pub fn auto_off_menu(lang: Lang, current: Option<u32>, target: &AnyObject, mtm: MainThreadMarker) -> Retained<NSMenu> {
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    let action = Some(sel!(chooseAutoOff:));

    let never = add_item(&menu, &tr(lang, &Msg::Never), action, target, mtm);
    never.setTag(0);
    never.setState(on_off(current.is_none()));
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    for minutes in AUTO_OFF_PRESETS {
        let item = add_item(&menu, &tr(lang, &Msg::Minutes(minutes)), action, target, mtm);
        item.setTag(minutes as isize);
        item.setState(on_off(current == Some(minutes)));
    }
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    let is_custom = current.is_some_and(|m| !AUTO_OFF_PRESETS.contains(&m));
    let custom_title = match current.filter(|_| is_custom) {
        Some(m) => format!("{} ({})", tr(lang, &Msg::Custom), tr(lang, &Msg::Minutes(m))),
        None => tr(lang, &Msg::Custom),
    };
    let custom = add_item(&menu, &custom_title, action, target, mtm);
    custom.setTag(TAG_CUSTOM);
    custom.setState(on_off(is_custom));
    menu
}

/// Same as system / English / Tiếng Việt, tagged by [`language_tag`].
/// Used by the status menu's submenu and the window's pop-up button.
pub fn language_menu(lang: Lang, chosen: Option<Lang>, target: &AnyObject, mtm: MainThreadMarker) -> Retained<NSMenu> {
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    let action = Some(sel!(chooseLanguage:));
    let system = add_item(&menu, &tr(lang, &Msg::SystemLanguage), action, target, mtm);
    system.setTag(language_tag(None));
    system.setState(on_off(chosen.is_none()));
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    for option in Lang::ALL {
        let item = add_item(&menu, option.name(), action, target, mtm);
        item.setTag(language_tag(Some(option)));
        item.setState(on_off(chosen == Some(option)));
    }
    menu
}

/// 0 = same as system, otherwise 1 + the language's place in `Lang::ALL`.
pub fn language_tag(choice: Option<Lang>) -> isize {
    choice.and_then(|lang| Lang::ALL.iter().position(|l| *l == lang)).map_or(0, |i| i as isize + 1)
}

/// Inverse of [`language_tag`].
pub fn language_of_tag(tag: isize) -> Option<Lang> {
    usize::try_from(tag - 1).ok().and_then(|i| Lang::ALL.get(i)).copied()
}

/// App menu with Quit (⌘Q) and Close (⌘W); invisible for a menu bar app but
/// it is what makes those shortcuts work in the window.
pub fn main_menu(lang: Lang, mtm: MainThreadMarker) -> Retained<NSMenu> {
    let bar = NSMenu::new(mtm);
    let app_item = NSMenuItem::new(mtm);
    let app_menu = NSMenu::new(mtm);
    let close = item(&tr(lang, &Msg::Close), Some(sel!(performClose:)), mtm);
    close.setKeyEquivalent(&NSString::from_str("w"));
    app_menu.addItem(&close);
    let quit = item(&tr(lang, &Msg::Quit), Some(sel!(terminate:)), mtm);
    quit.setKeyEquivalent(&NSString::from_str("q"));
    app_menu.addItem(&quit);
    app_item.setSubmenu(Some(&app_menu));
    bar.addItem(&app_item);

    // Edit shortcuts for the custom-minutes field; never shown, so no titles.
    let edit_item = NSMenuItem::new(mtm);
    let edit_menu = NSMenu::new(mtm);
    for (action, key) in [(sel!(cut:), "x"), (sel!(copy:), "c"), (sel!(paste:), "v"), (sel!(selectAll:), "a")] {
        let shortcut = item("", Some(action), mtm);
        shortcut.setKeyEquivalent(&NSString::from_str(key));
        edit_menu.addItem(&shortcut);
    }
    edit_item.setSubmenu(Some(&edit_menu));
    bar.addItem(&edit_item);
    bar
}

fn add_item(
    menu: &NSMenu,
    title: &str,
    action: Option<Sel>,
    target: &AnyObject,
    mtm: MainThreadMarker,
) -> Retained<NSMenuItem> {
    let new = item(title, action, mtm);
    match action {
        // SAFETY: target outlives the menu (it is the app delegate).
        Some(_) => unsafe { new.setTarget(Some(target)) },
        None => new.setEnabled(false),
    }
    menu.addItem(&new);
    new
}

fn item(title: &str, action: Option<Sel>, mtm: MainThreadMarker) -> Retained<NSMenuItem> {
    // SAFETY: the selector is either nil or answered by the target / responder chain.
    unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            action,
            &NSString::from_str(""),
        )
    }
}

fn on_off(on: bool) -> isize {
    if on { NSControlStateValueOn } else { NSControlStateValueOff }
}
