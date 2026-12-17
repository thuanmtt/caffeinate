//! The Caffeinate window: the same controls as the menu, laid out with room
//! for a per-process Stop button.

use std::cell::{Cell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, Message, sel};
use objc2_app_kit::{
    NSBackingStoreType, NSButton, NSColor, NSControlStateValueOff, NSControlStateValueOn, NSFont, NSLayoutAttribute,
    NSPopUpButton, NSStackView, NSSwitch, NSTextField, NSUserInterfaceLayoutOrientation, NSView, NSWindow,
    NSWindowStyleMask,
};
use objc2_foundation::{NSEdgeInsets, NSPoint, NSRect, NSSize, NSString};

use caffeinate::i18n::{Lang, Msg, tr};
use caffeinate::settings::{AUTO_OFF_PRESETS, Kind, Settings};
use caffeinate::view::{ProcRow, View};

use super::app::TAG_CUSTOM;
use super::menu::{auto_off_menu, language_menu, language_tag};

const WIDTH: f64 = 440.0;

pub struct Panel {
    lang: Lang,
    target: Retained<AnyObject>,
    window: Retained<NSWindow>,
    root: Retained<NSStackView>,
    switch: Retained<NSSwitch>,
    status: Retained<NSTextField>,
    hint: Retained<NSTextField>,
    rows: Retained<NSStackView>,
    kinds: Vec<Retained<NSButton>>,
    auto_off: Retained<NSPopUpButton>,
    login: Retained<NSButton>,
    /// What the row list and pop-up were last built from; rebuilt only on change.
    drawn_rows: RefCell<Vec<(i32, bool)>>,
    drawn_auto_off: Cell<Option<Option<u32>>>,
}

impl Panel {
    pub fn new(lang: Lang, chosen: Option<Lang>, target: &AnyObject, mtm: MainThreadMarker) -> Panel {
        let t = |m: Msg| tr(lang, &m);
        let switch = NSSwitch::new(mtm);
        wire(&switch, target, sel!(toggleAwake:));
        let status = label("", mtm);
        status.setFont(Some(&NSFont::boldSystemFontOfSize(15.0)));
        let top = hstack(&[&switch, &status], mtm);

        let hint = NSTextField::wrappingLabelWithString(&NSString::from_str(&t(Msg::TurnOffHint)), mtm);
        hint.setTextColor(Some(&NSColor::secondaryLabelColor()));
        hint.setPreferredMaxLayoutWidth(WIDTH - 40.0);

        let rows = vstack(&[], 6.0, mtm);
        let kinds: Vec<Retained<NSButton>> = Kind::ALL
            .into_iter()
            .enumerate()
            .map(|(i, kind)| {
                // SAFETY: target outlives the window; it answers toggleKind:.
                let b = unsafe {
                    NSButton::checkboxWithTitle_target_action(
                        &NSString::from_str(&t(Msg::KindLabel(kind))),
                        Some(target),
                        Some(sel!(toggleKind:)),
                        mtm,
                    )
                };
                b.setTag(i as isize);
                b
            })
            .collect();

        let auto_off = NSPopUpButton::new(mtm);
        let auto_off_row = hstack(&[&label(&t(Msg::AutoOff), mtm), &auto_off], mtm);
        // SAFETY: as above, for toggleLogin:.
        let login = unsafe {
            NSButton::checkboxWithTitle_target_action(
                &NSString::from_str(&t(Msg::OpenAtLogin)),
                Some(target),
                Some(sel!(toggleLogin:)),
                mtm,
            )
        };
        let language = NSPopUpButton::new(mtm);
        language.setMenu(Some(&language_menu(lang, chosen, target, mtm)));
        language.selectItemWithTag(language_tag(chosen));
        let language_row = hstack(&[&label(&t(Msg::Language), mtm), &language], mtm);

        let mut parts: Vec<Retained<NSView>> = vec![
            into_view(&top),
            into_view(&hint),
            into_view(&heading(&t(Msg::Running), mtm)),
            into_view(&rows),
            into_view(&heading(&t(Msg::PreventSleep), mtm)),
        ];
        parts.extend(kinds.iter().map(|b| into_view(&**b)));
        parts.extend([into_view(&auto_off_row), into_view(&login), into_view(&language_row)]);
        let refs: Vec<&NSView> = parts.iter().map(|v| &**v).collect();
        let root = vstack(&refs, 10.0, mtm);
        root.setEdgeInsets(NSEdgeInsets { top: 20.0, left: 20.0, bottom: 20.0, right: 20.0 });
        root.widthAnchor().constraintEqualToConstant(WIDTH).setActive(true);

        let window = make_window(&root, mtm);
        Panel {
            lang,
            target: target.retain(),
            window,
            root,
            switch,
            status,
            hint,
            rows,
            kinds,
            auto_off,
            login,
            drawn_rows: RefCell::new(Vec::new()),
            drawn_auto_off: Cell::new(None),
        }
    }

    pub fn is_visible(&self) -> bool {
        self.window.isVisible()
    }

    /// Shows the window at `top_left`, or centred if it was not already open.
    pub fn show(&self, top_left: Option<NSPoint>, mtm: MainThreadMarker) {
        match top_left {
            Some(point) => self.window.setFrameTopLeftPoint(point),
            None if !self.window.isVisible() => self.window.center(),
            None => {}
        }
        self.window.makeKeyAndOrderFront(None);
        #[allow(deprecated)]
        objc2_app_kit::NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
    }

    /// Closes the window and returns where its top-left corner was.
    pub fn close(&self) -> NSPoint {
        let frame = self.window.frame();
        self.window.close();
        top_left(frame)
    }

    pub fn draw(&self, view: &View, settings: &Settings, opens_at_login: bool, mtm: MainThreadMarker) {
        self.switch.setState(on_off(view.on));
        self.status.setStringValue(&NSString::from_str(&view.status_line));
        self.hint.setHidden(!view.on);
        self.draw_rows(&view.rows, mtm);
        for (button, kind) in self.kinds.iter().zip(Kind::ALL) {
            button.setState(on_off(settings.keeps(kind)));
            button.setEnabled(settings.can_toggle(kind));
        }
        self.draw_auto_off(settings.auto_off_minutes, mtm);
        self.login.setState(on_off(opens_at_login));
        // Grow and shrink downwards, like other Mac windows, by keeping the top-left corner.
        let corner = top_left(self.window.frame());
        self.window.setContentSize(self.root.fittingSize());
        self.window.setFrameTopLeftPoint(corner);
    }

    fn draw_rows(&self, rows: &[ProcRow], mtm: MainThreadMarker) {
        let shape: Vec<(i32, bool)> = rows.iter().map(|r| (r.pid, r.can_stop)).collect();
        if *self.drawn_rows.borrow() != shape {
            for old in self.rows.arrangedSubviews().iter() {
                old.removeFromSuperview();
            }
            if rows.is_empty() {
                self.rows.addArrangedSubview(&label(&tr(self.lang, &Msg::NoneRunning), mtm));
            }
            for row in rows {
                self.rows.addArrangedSubview(&self.row_view(row, mtm));
            }
            *self.drawn_rows.borrow_mut() = shape;
        }
        // Same processes: only the times changed, so update the labels in place.
        for (line, row) in self.rows.arrangedSubviews().iter().zip(rows) {
            if let Some(text) = line.subviews().firstObject().and_then(|v| v.downcast::<NSTextField>().ok()) {
                text.setStringValue(&NSString::from_str(&row.label));
            }
        }
    }

    fn row_view(&self, row: &ProcRow, mtm: MainThreadMarker) -> Retained<NSStackView> {
        let text = label(&row.label, mtm);
        // SAFETY: target outlives the window; it answers stopProc:.
        let stop = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(&tr(self.lang, &Msg::Stop)),
                Some(&self.target),
                Some(sel!(stopProc:)),
                mtm,
            )
        };
        stop.setTag(row.pid as isize);
        stop.setEnabled(row.can_stop);
        hstack(&[&text, &stop], mtm)
    }

    fn draw_auto_off(&self, minutes: Option<u32>, mtm: MainThreadMarker) {
        if self.drawn_auto_off.get() != Some(minutes) {
            self.auto_off.setMenu(Some(&auto_off_menu(self.lang, minutes, &self.target, mtm)));
            self.drawn_auto_off.set(Some(minutes));
        }
        // Always re-select: the pop-up moves its own selection on click, and a
        // cancelled "Custom…" must snap back to the value actually in use.
        let tag = match minutes {
            None => 0,
            Some(m) if AUTO_OFF_PRESETS.contains(&m) => m as isize,
            Some(_) => TAG_CUSTOM,
        };
        self.auto_off.selectItemWithTag(tag);
    }
}

fn make_window(content: &NSStackView, mtm: MainThreadMarker) -> Retained<NSWindow> {
    // SAFETY: released-when-closed is turned off right after, as objc2 requires
    // for windows not owned by a window controller.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WIDTH, 300.0)),
            NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    // SAFETY: see above.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(&NSString::from_str("Caffeinate"));
    window.setContentView(Some(content));
    window
}

fn top_left(frame: NSRect) -> NSPoint {
    NSPoint::new(frame.origin.x, frame.origin.y + frame.size.height)
}

fn wire(control: &objc2_app_kit::NSControl, target: &AnyObject, action: Sel) {
    // SAFETY: target outlives the window and answers `action`.
    unsafe {
        control.setTarget(Some(target));
        control.setAction(Some(action));
    }
}

fn label(text: &str, mtm: MainThreadMarker) -> Retained<NSTextField> {
    NSTextField::labelWithString(&NSString::from_str(text), mtm)
}

fn heading(text: &str, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let l = label(text, mtm);
    l.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
    l
}

fn into_view<V: AsRef<NSView>>(v: &V) -> Retained<NSView> {
    v.as_ref().retain()
}

fn vstack(views: &[&NSView], spacing: f64, mtm: MainThreadMarker) -> Retained<NSStackView> {
    let stack = NSStackView::new(mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    stack.setAlignment(NSLayoutAttribute::Leading);
    stack.setSpacing(spacing);
    for v in views {
        stack.addArrangedSubview(v);
    }
    stack
}

fn hstack(views: &[&NSView], mtm: MainThreadMarker) -> Retained<NSStackView> {
    let stack = NSStackView::new(mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    stack.setSpacing(10.0);
    for v in views {
        stack.addArrangedSubview(v);
    }
    stack
}

fn on_off(on: bool) -> isize {
    if on { NSControlStateValueOn } else { NSControlStateValueOff }
}
