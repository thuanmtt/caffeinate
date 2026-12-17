//! The About panel: the standard macOS one, with links under the version.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSAboutPanelOptionCredits, NSApplication, NSColor, NSFont, NSFontAttributeName, NSForegroundColorAttributeName,
    NSLinkAttributeName, NSMutableParagraphStyle, NSParagraphStyleAttributeName, NSTextAlignment,
};
use objc2_foundation::{NSDictionary, NSMutableAttributedString, NSRange, NSString, NSURL};

use caffeinate::i18n::{Lang, Msg, tr};

const REPO: &str = "https://github.com/thuanmtt/caffeinate";
const ISSUES: &str = "https://github.com/thuanmtt/caffeinate/issues";

pub fn show(lang: Lang, mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    let credits: Retained<AnyObject> = credits(lang).into_super().into_super().into();
    // SAFETY: the Credits option takes an NSAttributedString.
    let options = NSDictionary::from_retained_objects(&[unsafe { NSAboutPanelOptionCredits }], &[credits]);
    unsafe { app.orderFrontStandardAboutPanelWithOptions(&options) };
}

/// "GitHub | Report an issue", each one a link.
fn credits(lang: Lang) -> Retained<NSMutableAttributedString> {
    let issue = tr(lang, &Msg::ReportIssue);
    let parts: [(&str, Option<&str>); 3] = [("GitHub", Some(REPO)), ("  |  ", None), (&issue, Some(ISSUES))];

    let text = NSMutableAttributedString::new();
    for (part, url) in parts {
        let piece =
            NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &NSString::from_str(part));
        if let Some(url) = url.and_then(|u| NSURL::URLWithString(&NSString::from_str(u))) {
            add(&piece, unsafe { NSLinkAttributeName }, &url);
        }
        text.appendAttributedString(&piece);
    }

    let centred = NSMutableParagraphStyle::new();
    centred.setAlignment(NSTextAlignment::Center);
    // Without an explicit colour the text is black, which disappears in dark mode.
    add(&text, unsafe { NSForegroundColorAttributeName }, &NSColor::labelColor());
    add(&text, unsafe { NSFontAttributeName }, &NSFont::systemFontOfSize(NSFont::smallSystemFontSize()));
    add(&text, unsafe { NSParagraphStyleAttributeName }, &centred);
    text
}

/// Sets one attribute over the whole string.
fn add(text: &NSMutableAttributedString, key: &NSString, value: &AnyObject) {
    let all = NSRange::new(0, text.length());
    // SAFETY: each caller passes the value type AppKit documents for that key.
    unsafe { text.addAttribute_value_range(key, value, all) };
}
