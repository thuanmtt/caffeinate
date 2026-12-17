//! The app delegate: owns the menu bar item, refreshes once a second, and
//! handles every click from the menu and the window.

use std::cell::{Cell, OnceCell, Ref, RefCell};
use std::time::SystemTime;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSCellImagePosition, NSEventModifierFlags,
    NSEventType, NSImage, NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{
    NSNotification, NSObjectNSDelayedPerforming, NSObjectProtocol, NSPoint, NSRunLoop, NSRunLoopCommonModes, NSString,
    NSTimer,
};

use caffeinate::control::{self, StopError};
use caffeinate::i18n::{Lang, Msg, tr};
use caffeinate::procs::{self, Proc};
use caffeinate::settings::{Kind, Settings};
use caffeinate::state;
use caffeinate::view::{self, View, Viewer};

use super::{about, menu, platform, window::Panel};

/// Tag on the auto-off "Custom…" item; other auto-off items carry minutes (0 = never).
pub const TAG_CUSTOM: isize = -1;

pub struct Ivars {
    lang: Cell<Lang>,
    viewer: Viewer,
    settings: Cell<Settings>,
    procs: RefCell<Vec<Proc>>,
    status_item: OnceCell<Retained<NSStatusItem>>,
    /// The open menu's header row, kept so its countdown ticks while open.
    menu_header: RefCell<Option<Retained<NSMenuItem>>>,
    /// Built on first open; rebuilt when the language changes.
    panel: RefCell<Option<Panel>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; AppDelegate has no Drop.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _notification: &NSNotification) {
            self.launch();
            // Opened by hand: show the window. At login: stay in the menu bar only.
            if !platform::launched_at_login() {
                self.show_panel(None);
            }
        }

        /// Opening the app again while it runs (Finder, Spotlight, Launchpad) shows the window.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_handle_reopen(&self, _app: &NSApplication, _has_visible_windows: bool) -> bool {
            self.show_panel(None);
            false
        }
    }

    impl AppDelegate {
        #[unsafe(method(tick:))]
        fn tick(&self, _timer: &NSTimer) {
            self.refresh();
        }

        #[unsafe(method(statusClicked:))]
        fn status_clicked(&self, _sender: &AnyObject) {
            let event = NSApplication::sharedApplication(self.mtm()).currentEvent();
            let Some(event) = event else { return };
            let control = event.modifierFlags().contains(NSEventModifierFlags::Control);
            // Toggle only on a real left click: stopping is destructive, so any
            // other event that reaches this action must not count as one.
            match event.r#type() {
                NSEventType::LeftMouseUp if !control => self.toggle_awake(),
                // Ctrl-click, right click, and keyboard or VoiceOver presses.
                _ => self.pop_up_menu(),
            }
        }

        #[unsafe(method(toggleAwake:))]
        fn toggle_awake_action(&self, _sender: &AnyObject) {
            self.toggle_awake();
        }

        #[unsafe(method(stopProc:))]
        fn stop_proc_action(&self, sender: &AnyObject) {
            self.stop_one(tag_of(sender) as i32);
        }

        #[unsafe(method(toggleKind:))]
        fn toggle_kind_action(&self, sender: &AnyObject) {
            let Some(kind) = Kind::ALL.get(tag_of(sender) as usize) else { return };
            let next = self.settings().toggled(*kind);
            self.apply_settings(next, Restart::KeepEndTime);
        }

        #[unsafe(method(chooseAutoOff:))]
        fn choose_auto_off_action(&self, sender: &AnyObject) {
            let lang = self.lang();
            let minutes = match tag_of(sender) {
                TAG_CUSTOM => match platform::ask_auto_off_minutes(lang, self.settings().auto_off_minutes, self.mtm()) {
                    Some(m) => Some(m),
                    None => return self.refresh(),
                },
                0 => None,
                m => u32::try_from(m).ok(),
            };
            self.apply_settings(self.settings().with_auto_off(minutes), Restart::FromNow);
        }

        #[unsafe(method(toggleLogin:))]
        fn toggle_login_action(&self, _sender: &AnyObject) {
            platform::toggle_open_at_login(self.lang(), self.mtm());
            self.refresh();
        }

        #[unsafe(method(showPanel:))]
        fn show_panel_action(&self, _sender: &AnyObject) {
            self.show_panel(None);
        }

        #[unsafe(method(chooseLanguage:))]
        fn choose_language_action(&self, sender: &AnyObject) {
            platform::save_lang(menu::language_of_tag(tag_of(sender)));
            // The window is rebuilt in the new language, so wait until its pop-up
            // has finished sending this action before closing it.
            // SAFETY: applyLanguage: is defined below and takes an object argument.
            unsafe { self.performSelector_withObject_afterDelay(sel!(applyLanguage:), None, 0.0) };
        }

        #[unsafe(method(applyLanguage:))]
        fn apply_language(&self, _arg: Option<&AnyObject>) {
            let lang = platform::lang();
            self.ivars().lang.set(lang);
            NSApplication::sharedApplication(self.mtm()).setMainMenu(Some(&menu::main_menu(lang, self.mtm())));
            let old = self.ivars().panel.borrow_mut().take();
            match old.filter(|p| p.is_visible()) {
                Some(open) => self.show_panel(Some(open.close())),
                None => self.refresh(),
            }
        }

        #[unsafe(method(showAbout:))]
        fn show_about_action(&self, _sender: &AnyObject) {
            about::show(self.lang(), self.mtm());
        }
    }
);

/// What happens to this app's own running caffeinate when settings change.
#[derive(Clone, Copy)]
enum Restart {
    /// Sleep kinds changed: same end time, new flags.
    KeepEndTime,
    /// Auto-off changed: the new timer starts now.
    FromNow,
}

fn tag_of(sender: &AnyObject) -> isize {
    // SAFETY: every sender wired to these actions is an NSView or NSMenuItem, both answer `tag`.
    unsafe { msg_send![sender, tag] }
}

impl AppDelegate {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let ivars = Ivars {
            lang: Cell::new(platform::lang()),
            // SAFETY: getuid has no preconditions.
            viewer: Viewer { pid: std::process::id() as i32, uid: unsafe { libc::getuid() } },
            settings: Cell::new(platform::load_settings()),
            procs: RefCell::new(Vec::new()),
            status_item: OnceCell::new(),
            menu_header: RefCell::new(None),
            panel: RefCell::new(None),
        };
        let this = Self::alloc(mtm).set_ivars(ivars);
        // SAFETY: NSObject's init has this signature.
        unsafe { msg_send![super(this), init] }
    }

    fn launch(&self) {
        let mtm = self.mtm();
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        app.setMainMenu(Some(&menu::main_menu(self.lang(), mtm)));

        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        if let Some(button) = item.button(mtm) {
            // SAFETY: self outlives the status item; the selector matches a method above.
            unsafe {
                button.setTarget(Some(self.as_any()));
                button.setAction(Some(sel!(statusClicked:)));
            }
            button.sendActionOn(objc2_app_kit::NSEventMask::LeftMouseUp | objc2_app_kit::NSEventMask::RightMouseUp);
        }
        let _ = self.ivars().status_item.set(item);

        // SAFETY: self is a valid target for the `tick:` selector and outlives the timer.
        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(1.0, self.as_any(), sel!(tick:), None, true)
        };
        // Common modes keep the countdown ticking while a menu is open.
        // SAFETY: NSRunLoopCommonModes is a valid run loop mode constant.
        unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        self.refresh();
    }

    fn as_any(&self) -> &AnyObject {
        self.as_ref()
    }

    fn settings(&self) -> Settings {
        self.ivars().settings.get()
    }

    fn lang(&self) -> Lang {
        self.ivars().lang.get()
    }

    fn panel(&self) -> Ref<'_, Panel> {
        if self.ivars().panel.borrow().is_none() {
            let panel = Panel::new(self.lang(), platform::chosen_lang(), self.as_any(), self.mtm());
            *self.ivars().panel.borrow_mut() = Some(panel);
        }
        Ref::map(self.ivars().panel.borrow(), |p| p.as_ref().expect("built above"))
    }

    fn show_panel(&self, top_left: Option<NSPoint>) {
        self.panel().show(top_left, self.mtm());
        self.refresh();
    }

    /// Re-reads the processes and redraws everything that is visible.
    fn refresh(&self) {
        let procs = procs::scan();
        let view = view::build(self.lang(), &procs, self.ivars().viewer, SystemTime::now());
        *self.ivars().procs.borrow_mut() = procs;
        self.draw_status_item(&view);
        if let Some(header) = self.ivars().menu_header.borrow().as_ref() {
            header.setTitle(&NSString::from_str(&view.status_line));
        }
        if let Some(panel) = self.ivars().panel.borrow().as_ref().filter(|p| p.is_visible()) {
            panel.draw(&view, &self.settings(), platform::opens_at_login(), self.mtm());
        }
    }

    fn draw_status_item(&self, view: &View) {
        let Some(button) = self.ivars().status_item.get().and_then(|i| i.button(self.mtm())) else { return };
        let symbol = if view.on { "cup.and.saucer.fill" } else { "cup.and.saucer" };
        let description = NSString::from_str(&view.status_line);
        if let Some(image) =
            NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(symbol), Some(&description))
        {
            image.setTemplate(true);
            button.setImage(Some(&image));
        }
        let title = view.countdown.as_ref().map_or(String::new(), |c| format!(" {c}"));
        button.setTitle(&NSString::from_str(&title));
        let position =
            if view.countdown.is_some() { NSCellImagePosition::ImageLeading } else { NSCellImagePosition::ImageOnly };
        button.setImagePosition(position);
        button.setToolTip(Some(&description));
    }

    fn pop_up_menu(&self) {
        let mtm = self.mtm();
        self.refresh();
        let procs = self.ivars().procs.borrow().clone();
        let view = view::build(self.lang(), &procs, self.ivars().viewer, SystemTime::now());
        let built = menu::status_menu(
            self.lang(),
            platform::chosen_lang(),
            &view,
            &self.settings(),
            platform::opens_at_login(),
            self.as_any(),
            mtm,
        );
        *self.ivars().menu_header.borrow_mut() = Some(built.header);
        // Pop up under the button instead of attaching the menu and calling
        // performClick: that re-sends statusClicked: when the menu closes.
        if let Some(button) = self.ivars().status_item.get().and_then(|item| item.button(mtm)) {
            let below = NSPoint::new(0.0, button.bounds().size.height + 5.0);
            built.menu.popUpMenuPositioningItem_atLocation_inView(None, below, Some(&button));
        }
        *self.ivars().menu_header.borrow_mut() = None;
    }

    fn toggle_awake(&self) {
        let procs = procs::scan();
        if procs.is_empty() {
            self.start(&self.settings().caffeinate_args(None));
        } else {
            self.stop_all(&procs);
        }
        self.refresh();
    }

    fn start(&self, args: &[String]) -> bool {
        let Err(error) = control::start(args) else { return true };
        let lang = self.lang();
        platform::show_message(lang, &tr(lang, &Msg::StartFailed(error.to_string())), self.mtm());
        false
    }

    fn stop_all(&self, procs: &[Proc]) {
        let lang = self.lang();
        let mine = procs.iter().any(control::is_mine);
        let failure = if mine {
            control::stop_all_mine(procs).into_iter().next()
        } else {
            procs.first().map(|p| (p.clone(), StopError::NotYours))
        };
        if let Some((proc, error)) = failure {
            platform::show_message(lang, &tr(lang, &stop_message(proc.pid, error)), self.mtm());
        }
    }

    fn stop_one(&self, pid: i32) {
        let Some(proc) = procs::scan().into_iter().find(|p| p.pid == pid) else { return self.refresh() };
        if let Err(error) = control::stop(&proc) {
            let lang = self.lang();
            platform::show_message(lang, &tr(lang, &stop_message(pid, error)), self.mtm());
        }
        self.refresh();
    }

    /// Saves new settings and restarts this app's own caffeinate so they apply now.
    /// Processes started elsewhere are left alone.
    fn apply_settings(&self, next: Settings, restart: Restart) {
        self.ivars().settings.set(next);
        platform::save_settings(&next);
        let own: Vec<Proc> = procs::scan().into_iter().filter(|p| p.parent_pid == self.ivars().viewer.pid).collect();
        let now = SystemTime::now();
        for proc in &own {
            let timeout = match restart {
                Restart::FromNow => None,
                Restart::KeepEndTime => state::ends_at(proc).map(|at| state::remaining(at, now).as_secs().max(1)),
            };
            // Start the replacement first: if it fails, the running one stays.
            if self.start(&next.caffeinate_args(timeout)) {
                let _ = control::stop(proc);
            }
        }
        self.refresh();
    }
}

fn stop_message(pid: i32, error: StopError) -> Msg {
    match error {
        StopError::NotYours => Msg::StopNotYours(pid),
        StopError::Denied => Msg::StopDenied(pid),
    }
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("Caffeinate must start on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    let delegate = AppDelegate::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
}
