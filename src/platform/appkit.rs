//! What Picha asks of AppKit that Rune doesn't offer:
//!
//! - its words, in the language macOS runs Picha in, from the string tables of macOS's own
//!   apps and frameworks (see `i18n::system`);
//! - the apps that can open a photo, for Open With;
//! - printing through another app, as Finder's File > Print does;
//! - the system's list of recently opened documents, which macOS keeps for Picha and also
//!   shows in its Dock menu and in Apple menu > Recent Items;
//! - the symbols beside the menu bar's items;
//! - an Edit menu without Emoji & Symbols;
//! - which app photos open in, and asking for it to be Picha;
//! - remembering whether the window floats on top;
//! - how many pixels the screens have to a point.
//!
//! Tests reach macOS only to read words. Printing is written down for the test to read, Open
//! With offers Preview alone, the recent list is left alone, the language is English, and which
//! app photos open in is the test's to say.

#![allow(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use rune_objc::foundation::{NSArray, NSBundle};
use rune_objc::{AnyObject, NSString, Retained, autoreleasepool, class, msg_send};

use crate::error::Error;

/// What sits beside a menu item's title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Icon {
    /// An SF Symbol, by name.
    Symbol(&'static str),
    /// The icon Finder shows for a file or app.
    File(PathBuf),
}

/// An app macOS would open a photo with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opener {
    pub path: PathBuf,
    /// Its name as Finder shows it, in the user's language.
    pub name: String,
}

/// The language macOS runs Picha in, from those its own menus are translated into: the first
/// of the user's preferred languages that AppKit speaks, as an Apple localization (`de`,
/// `en_GB`, `zh_CN`).
pub fn language() -> String {
    #[cfg(test)]
    return "en".into();
    #[cfg(not(test))]
    autoreleasepool(|| {
        let Some(appkit) = bundle(APPKIT) else {
            return "en".into();
        };
        // SAFETY: `appkit` is a live NSBundle; both methods return autoreleased NSArrays of
        // NSStrings, kept while the pool is.
        let preferred = unsafe {
            let all: *mut AnyObject = msg_send![appkit.as_objc_ptr(), localizations];
            let preferred: *mut NSArray = msg_send![
                class!(NSBundle),
                preferredLocalizationsFromArray: all,
                forPreferences: std::ptr::null_mut::<AnyObject>()
            ];
            Retained::retain_raw(preferred)
        };
        preferred
            .and_then(|langs| strings(&langs).into_iter().next())
            .unwrap_or_else(|| "en".into())
    })
}

/// AppKit, whose languages are the ones macOS's menus come in.
#[cfg(not(test))]
const APPKIT: &str = "/System/Library/Frameworks/AppKit.framework";

/// The string `key` in the table `table` of the app or framework at `bundle`, in `language`, or
/// `english` where macOS has none.
pub fn localized(
    bundle_path: &str,
    table: &str,
    key: &str,
    english: &str,
    language: &str,
) -> String {
    autoreleasepool(|| {
        let Some(bundle) = bundle(bundle_path) else {
            return english.to_string();
        };
        let (key, value, table) = (
            NSString::from_str(key),
            NSString::from_str(english),
            NSString::from_str(table),
        );
        let language = NSString::from_str(language);
        // SAFETY: `bundle` is a live NSBundle and the rest live NSStrings, as
        // `-localizedStringForKey:value:table:localizations:` (macOS 13) takes. It returns an
        // autoreleased NSString, `value` when the table has no such key.
        let found = unsafe {
            let languages = NSArray::from_ptrs(&[language.as_objc_ptr()]);
            let found: *const AnyObject = msg_send![
                bundle.as_objc_ptr(),
                localizedStringForKey: key.as_objc_ptr(),
                value: value.as_objc_ptr(),
                table: table.as_objc_ptr(),
                localizations: languages.as_ptr()
            ];
            NSString::retain_ptr(found)
        };
        found.map_or_else(|| english.to_string(), |s| s.to_string())
    })
}

fn bundle(path: &str) -> Option<Retained<NSBundle>> {
    let path = NSString::from_str(path);
    // SAFETY: `+bundleWithPath:` returns an autoreleased NSBundle, or nil when there's none.
    unsafe {
        let found: *mut NSBundle = msg_send![class!(NSBundle), bundleWithPath: path.as_objc_ptr()];
        Retained::retain_raw(found)
    }
}

/// The strings in an NSArray of NSStrings.
#[cfg(not(test))]
fn strings(array: &NSArray) -> Vec<String> {
    array
        .to_vec()
        .into_iter()
        // SAFETY: the caller's array holds only NSStrings.
        .filter_map(|s| unsafe { NSString::retain_ptr(Retained::into_raw(s)) })
        .map(|s| s.to_string())
        .collect()
}

/// The apps that can open `file`: the default first, then the rest by name. Picha isn't
/// among them.
pub fn openers(file: &Path) -> Vec<Opener> {
    #[cfg(test)]
    {
        let _ = file;
        vec![Opener {
            path: super::apps::PREVIEW.into(),
            name: "Preview".into(),
        }]
    }
    #[cfg(not(test))]
    os::openers(file)
}

/// Asks the app bundle at `app` to print `file`: it opens the file and shows its Print dialog.
pub fn print_with(app: &Path, file: &Path) -> Result<(), Error> {
    #[cfg(not(test))]
    return os::print_with(app, file);
    #[cfg(test)]
    {
        PRINTED.with(|p| p.borrow_mut().push((app.to_path_buf(), file.to_path_buf())));
        Ok(())
    }
}

/// The files in Picha's recent documents, newest first.
pub fn recent() -> Vec<PathBuf> {
    #[cfg(not(test))]
    return os::recent();
    #[cfg(test)]
    Vec::new()
}

/// Puts `path` at the top of Picha's recent documents.
pub fn note_recent(path: &Path) {
    #[cfg(not(test))]
    os::note_recent(path);
    #[cfg(test)]
    let _ = path;
}

/// Empties Picha's recent documents.
pub fn clear_recent() {
    #[cfg(not(test))]
    os::clear_recent();
}

/// The kinds of photo Picha views, as `assets/Info.plist` tells macOS: those it can be the app
/// they open in.
pub const PHOTO_TYPES: [&str; 7] = [
    "public.jpeg",
    "public.png",
    "com.compuserve.gif",
    "org.webmproject.webp",
    "com.microsoft.bmp",
    "public.heic",
    "public.heif",
];

/// Which app photos open in, as far as Picha is concerned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Viewer {
    /// Every kind of photo Picha views opens in Picha.
    Picha,
    /// Some kinds open in another app.
    Another,
    /// Picha isn't in Applications (see `platform::installed`), so photos can't be opened in it
    /// from wherever it is.
    #[default]
    Uninstalled,
}

/// Which app photos open in.
pub fn viewer() -> Viewer {
    #[cfg(test)]
    return DEFAULT_VIEWER.with(|d| d.borrow().viewer);
    #[cfg(not(test))]
    os::viewer()
}

/// Asks macOS to open every kind of photo Picha views in Picha. macOS answers for each kind in
/// its own time, on a thread of its own, so the answers come through the receiver, one for each
/// of `PHOTO_TYPES`. Picha has to be in Applications.
pub fn make_default_viewer() -> Receiver<Result<(), Error>> {
    #[cfg(not(test))]
    return os::make_default_viewer();
    #[cfg(test)]
    {
        let (answer, answers) = std::sync::mpsc::channel();
        DEFAULT_VIEWER.with(|d| d.borrow_mut().viewer = Viewer::Picha);
        for _ in PHOTO_TYPES {
            answer.send(Ok(())).ok();
        }
        answers
    }
}

/// Whether Picha has asked yet if photos should open in it. It asks only the once, and its
/// preferences remember that it has.
pub fn offered_default() -> bool {
    #[cfg(test)]
    return DEFAULT_VIEWER.with(|d| d.borrow().offered);
    #[cfg(not(test))]
    os::offered_default()
}

/// Remembers that Picha has asked if photos should open in it.
pub fn note_offered_default() {
    #[cfg(test)]
    DEFAULT_VIEWER.with(|d| d.borrow_mut().offered = true);
    #[cfg(not(test))]
    os::note_offered_default();
}

/// Asks, in a dialog, whether photos should open in Picha, and says whether the answer was yes.
pub fn ask_to_be_default() -> bool {
    #[cfg(test)]
    return DEFAULT_VIEWER.with(|d| {
        let mut d = d.borrow_mut();
        d.asked += 1;
        d.answer
    });
    #[cfg(not(test))]
    os::ask_to_be_default()
}

/// How many pixels the sharpest screen has to a point: 2 on a Retina display. Photos are decoded
/// for it, so none shows soft on any screen.
pub fn backing_scale() -> f32 {
    #[cfg(test)]
    return 2.0;
    #[cfg(not(test))]
    os::backing_scale()
}

/// The room the window's content has on the screen it opens on, in points: the screen less the
/// menu bar, the Dock and the window's title bar. In tests there's none unless one says, so
/// their window keeps the size it opens at.
pub fn room() -> Option<[f32; 2]> {
    #[cfg(test)]
    return ROOM.get();
    #[cfg(not(test))]
    os::room()
}

/// Whether the window floats on top of other apps' windows, as View > Float on Top last left it.
/// Picha's preferences remember it, so it holds from one photo opened from Finder to the next.
pub fn floats_on_top() -> bool {
    #[cfg(test)]
    return FLOATS_ON_TOP.get();
    #[cfg(not(test))]
    os::floats_on_top()
}

/// Remembers whether the window floats on top.
pub fn note_floats_on_top(on: bool) {
    #[cfg(test)]
    FLOATS_ON_TOP.set(on);
    #[cfg(not(test))]
    os::note_floats_on_top(on);
}

/// Says which icon goes beside each menu item, by its title. Rune doesn't put icons on menu
/// items, and makes the items afresh each time the app sets the menu bar, so they're put on as
/// a menu opens, once `watch_menus` has been called.
pub fn set_menu_icons(icons: Vec<(String, Icon)>) {
    #[cfg(not(test))]
    os::ICONS.with(|i| {
        *i.borrow_mut() = icons
            .into_iter()
            .map(|(title, icon)| (os::key(&title), icon))
            .collect();
    });
    #[cfg(test)]
    let _ = icons;
}

/// Starts putting icons on the menu bar's items as its menus open.
pub fn watch_menus() {
    #[cfg(not(test))]
    os::watch_menus();
}

/// Keeps Emoji & Symbols (⌃⌘Space) out of the Edit menu, where AppKit and Rune each put it in
/// every app: Picha has nothing to type into. Call it before the app runs, so it's gone from
/// the first menu bar on.
pub fn leave_out_emoji_palette() {
    #[cfg(not(test))]
    os::leave_out_emoji_palette();
}

#[cfg(test)]
thread_local! {
    /// What each test asked to print, and with which app.
    pub static PRINTED: std::cell::RefCell<Vec<(PathBuf, PathBuf)>> = const {
        std::cell::RefCell::new(Vec::new())
    };

    /// Which app photos open in for each test, and what's asked about it.
    pub static DEFAULT_VIEWER: std::cell::RefCell<DefaultViewer> =
        std::cell::RefCell::new(DefaultViewer::default());

    /// Whether each test's window floats on top.
    pub static FLOATS_ON_TOP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };

    /// The room each test's screen has for the window, if it says.
    pub static ROOM: std::cell::Cell<Option<[f32; 2]>> = const { std::cell::Cell::new(None) };
}

/// Which app photos open in for a test, and what's asked about it.
#[cfg(test)]
#[derive(Debug, Default)]
pub struct DefaultViewer {
    pub viewer: Viewer,
    /// Whether Picha has asked if photos should open in it.
    pub offered: bool,
    /// How many times it's asked.
    pub asked: usize,
    /// What the test answers when it's asked.
    pub answer: bool,
}

#[cfg(test)]
mod tests {
    use super::PHOTO_TYPES;

    /// Picha asks to be the app for the kinds of photo it tells macOS it views, and no others.
    #[test]
    fn the_kinds_of_photo_are_those_info_plist_lists() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/Info.plist");
        let plist = std::fs::read_to_string(path).unwrap();
        let (_, after) = plist
            .split_once("<key>LSItemContentTypes</key>")
            .expect("Info.plist lists the kinds of photo");
        let (listed, _) = after.split_once("</array>").unwrap();
        let listed: Vec<&str> = listed
            .split("<string>")
            .skip(1)
            .filter_map(|s| s.split_once("</string>").map(|(kind, _)| kind))
            .collect();
        assert_eq!(listed, PHOTO_TYPES);
    }
}

#[cfg(not(test))]
mod os {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::ffi::c_int;
    use std::panic::{self, AssertUnwindSafe};
    use std::path::{Path, PathBuf};
    use std::ptr::{self, NonNull};

    use rune_objc::app_kit::{
        NSApplication, NSImage, NSMenu, NSMenuDidBeginTrackingNotification, NSWorkspace,
        NSWorkspaceOpenConfiguration,
    };
    use std::sync::mpsc::{self, Receiver};

    use rune::{MessageButton, MessageDialog};
    use rune_objc::foundation::{NSArray, NSError, NSNotification, NSNotificationCenter, NSURL};
    use rune_objc::{
        AnyObject, BOOL, NSPoint, NSRect, NSSize, NSString, RcBlock, Retained, Sel,
        autoreleasepool, class, from_objc_bool, msg_send, objc_bool, sel,
    };

    use super::{Icon, Opener, PHOTO_TYPES, Viewer};
    use crate::error::Error;
    use crate::i18n::{self, key, t};

    unsafe extern "C" {
        fn pthread_main_np() -> c_int;
    }

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {
        static NSMenuDidAddItemNotification: *const AnyObject;
    }

    // For `UTType`, the kinds of file macOS knows.
    #[link(name = "UniformTypeIdentifiers", kind = "framework")]
    unsafe extern "C" {}

    fn on_main_thread() -> bool {
        // SAFETY: `pthread_main_np` only reads the calling thread's identity.
        unsafe { pthread_main_np() != 0 }
    }

    fn file_url(path: &Path) -> Option<Retained<NSURL>> {
        Some(NSURL::file_url_with_path(&NSString::from_str(
            path.to_str()?,
        )))
    }

    fn url_path(url: &NSURL) -> Option<PathBuf> {
        url.path().map(|path| PathBuf::from(path.to_string()))
    }

    pub fn openers(file: &Path) -> Vec<Opener> {
        let Some(url) = file_url(file) else {
            return Vec::new();
        };
        autoreleasepool(|| {
            let workspace = NSWorkspace::shared_workspace();
            // SAFETY: `workspace` and `url` are live. `-URLForApplicationToOpenURL:` returns an
            // autoreleased NSURL or nil, and `-URLsForApplicationsToOpenURL:` (macOS 12) an
            // autoreleased NSArray of NSURLs.
            let (default, all) = unsafe {
                let default: *mut NSURL = msg_send![
                    workspace.as_objc_ptr(),
                    URLForApplicationToOpenURL: url.as_objc_ptr()
                ];
                let all: *mut NSArray = msg_send![
                    workspace.as_objc_ptr(),
                    URLsForApplicationsToOpenURL: url.as_objc_ptr()
                ];
                (Retained::retain_raw(default), Retained::retain_raw(all))
            };
            let default = default.as_deref().and_then(url_path);
            let mine = std::env::current_exe().ok();
            let mut apps: Vec<Opener> = all
                .map(|all| all.to_vec())
                .unwrap_or_default()
                .into_iter()
                .filter_map(|url| {
                    // SAFETY: every element is an NSURL.
                    let url: Retained<NSURL> = unsafe { url.cast() };
                    url_path(&url)
                })
                .filter(|app| !mine.as_ref().is_some_and(|me| me.starts_with(app)))
                .map(|path| Opener {
                    name: display_name(&path),
                    path,
                })
                .collect();
            apps.sort_by(|a, b| {
                let first = |app: &Opener| Some(&app.path) != default.as_ref();
                (first(a), a.name.to_lowercase()).cmp(&(first(b), b.name.to_lowercase()))
            });
            apps.dedup_by(|a, b| a.path == b.path);
            apps
        })
    }

    /// The name Finder shows for the app at `path`, in the user's language.
    fn display_name(path: &Path) -> String {
        let fallback = || {
            path.file_stem()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        };
        let Some(text) = path.to_str() else {
            return fallback();
        };
        let text = NSString::from_str(text);
        // SAFETY: `+defaultManager` is the process's file manager, and `-displayNameAtPath:`
        // returns an autoreleased NSString.
        let name = unsafe {
            let manager: *mut AnyObject = msg_send![class!(NSFileManager), defaultManager];
            let name: *const AnyObject = msg_send![manager, displayNameAtPath: text.as_objc_ptr()];
            NSString::retain_ptr(name)
        };
        let name = name.map_or_else(fallback, |n| n.to_string());
        name.strip_suffix(".app")
            .map_or(name.clone(), str::to_string)
    }

    pub fn print_with(app: &Path, file: &Path) -> Result<(), Error> {
        let (Some(app), Some(file)) = (file_url(app), file_url(file)) else {
            return Err(Error::UnfollowablePath);
        };
        let workspace = NSWorkspace::shared_workspace();
        let configuration = NSWorkspaceOpenConfiguration::configuration();
        // SAFETY: `configuration` is a live NSWorkspaceOpenConfiguration, which has had
        // `forPrinting` since macOS 10.15, and `files` holds only the live NSURL `file`. No
        // completion handler is passed.
        unsafe {
            let (): () = msg_send![configuration.as_objc_ptr(), setForPrinting: objc_bool(true)];
            let files = NSArray::from_ptrs(&[file.as_objc_ptr()]);
            workspace.open_urls_with_application(&files, &app, &configuration, None);
        }
        Ok(())
    }

    /// AppKit's document controller, which keeps the recent list. Like the rest of AppKit, it's
    /// only to be used from the main thread, where Rune runs the app; elsewhere this is `None`.
    fn documents() -> Option<*mut AnyObject> {
        if !on_main_thread() {
            return None;
        }
        // SAFETY: `+[NSDocumentController sharedDocumentController]` makes or returns the
        // process's controller, which lives as long as the process.
        let controller: *mut AnyObject =
            unsafe { msg_send![class!(NSDocumentController), sharedDocumentController] };
        (!controller.is_null()).then_some(controller)
    }

    pub fn recent() -> Vec<PathBuf> {
        let Some(controller) = documents() else {
            return Vec::new();
        };
        autoreleasepool(|| {
            // SAFETY: `controller` is live, and `recentDocumentURLs` returns an autoreleased
            // NSArray of NSURLs, which `retain_raw` keeps.
            let Some(urls) = (unsafe {
                let urls: *mut NSArray = msg_send![controller, recentDocumentURLs];
                Retained::retain_raw(urls)
            }) else {
                return Vec::new();
            };
            urls.to_vec()
                .into_iter()
                .filter_map(|url| {
                    // SAFETY: every element of `recentDocumentURLs` is an NSURL.
                    let url: Retained<NSURL> = unsafe { url.cast() };
                    url_path(&url)
                })
                .collect()
        })
    }

    pub fn note_recent(path: &Path) {
        if let (Some(controller), Some(url)) = (documents(), file_url(path)) {
            // SAFETY: both are live, and `noteNewRecentDocumentURL:` takes a file URL.
            unsafe {
                let (): () = msg_send![controller, noteNewRecentDocumentURL: url.as_objc_ptr()];
            }
        }
    }

    pub fn clear_recent() {
        if let Some(controller) = documents() {
            // SAFETY: `controller` is live; the sender is unused and may be nil.
            unsafe {
                let (): () =
                    msg_send![controller, clearRecentDocuments: ptr::null_mut::<AnyObject>()];
            }
        }
    }

    /// The UTType macOS knows the kind of file `id` by.
    fn content_type(id: &str) -> Option<Retained<AnyObject>> {
        let id = NSString::from_str(id);
        // SAFETY: `+[UTType typeWithIdentifier:]` (macOS 11) returns an autoreleased UTType, or
        // nil for an identifier it doesn't know.
        unsafe {
            let kind: *mut AnyObject =
                msg_send![class!(UTType), typeWithIdentifier: id.as_objc_ptr()];
            Retained::retain_raw(kind)
        }
    }

    /// The bundle identifier of the app at `path`, by which macOS knows it whichever copy of it
    /// it finds.
    fn bundle_id(path: &Path) -> Option<String> {
        super::bundle(path.to_str()?)?
            .bundle_identifier()
            .map(|id| id.to_string())
    }

    pub fn viewer() -> Viewer {
        let Some(picha) = crate::platform::installed().and_then(|app| bundle_id(&app)) else {
            return Viewer::Uninstalled;
        };
        autoreleasepool(|| {
            let workspace = NSWorkspace::shared_workspace();
            let opens_in_picha = |id: &str| {
                let Some(kind) = content_type(id) else {
                    return false;
                };
                // SAFETY: `workspace` and `kind` are live. `-URLForApplicationToOpenContentType:`
                // (macOS 12) returns an autoreleased NSURL, or nil when no app opens the kind.
                let app = unsafe {
                    let app: *mut NSURL = msg_send![
                        workspace.as_objc_ptr(),
                        URLForApplicationToOpenContentType: kind.as_ptr()
                    ];
                    Retained::retain_raw(app)
                };
                app.as_deref()
                    .and_then(url_path)
                    .and_then(|app| bundle_id(&app))
                    .is_some_and(|app| app == picha)
            };
            if PHOTO_TYPES.into_iter().all(opens_in_picha) {
                Viewer::Picha
            } else {
                Viewer::Another
            }
        })
    }

    pub fn make_default_viewer() -> Receiver<Result<(), Error>> {
        let (answer, answers) = mpsc::channel();
        let Some(picha) = crate::platform::installed().as_deref().and_then(file_url) else {
            answer.send(Err(Error::NotDefault(None))).ok();
            return answers;
        };
        autoreleasepool(|| {
            let workspace = NSWorkspace::shared_workspace();
            for id in PHOTO_TYPES {
                let Some(kind) = content_type(id) else {
                    answer.send(Err(Error::NotDefault(None))).ok();
                    continue;
                };
                let answer = answer.clone();
                let done: RcBlock<dyn Fn(*mut NSError)> =
                    RcBlock::new(move |error: *mut NSError| {
                        // SAFETY: macOS passes nil, or an NSError that's live while the block runs.
                        let why = panic::catch_unwind(AssertUnwindSafe(|| {
                            unsafe { error.as_ref() }.map(|e| e.localized_description().to_string())
                        }));
                        answer
                            .send(match why {
                                Ok(None) => Ok(()),
                                Ok(Some(why)) => Err(Error::NotDefault(Some(why))),
                                Err(_) => Err(Error::NotDefault(None)),
                            })
                            .ok();
                    });
                // SAFETY: `workspace`, `picha` and `kind` are live.
                // `-setDefaultApplicationAtURL:toOpenContentType:completionHandler:` (macOS 12)
                // copies the block, and calls it on a queue of its own once macOS has answered,
                // which may be after asking the user.
                unsafe {
                    let (): () = msg_send![
                        workspace.as_objc_ptr(),
                        setDefaultApplicationAtURL: picha.as_objc_ptr(),
                        toOpenContentType: kind.as_ptr(),
                        completionHandler: done.as_ptr()
                    ];
                }
            }
        });
        answers
    }

    /// Where Picha's preferences remember that it's asked if photos should open in it.
    const OFFERED: &str = "OfferedToBeDefaultViewer";

    /// Picha's preferences.
    fn defaults() -> *mut AnyObject {
        // SAFETY: `+standardUserDefaults` returns the process's defaults, which live as long as
        // it does.
        unsafe { msg_send![class!(NSUserDefaults), standardUserDefaults] }
    }

    pub fn offered_default() -> bool {
        let key = NSString::from_str(OFFERED);
        // SAFETY: the defaults are live, and `-boolForKey:` reads NO for a key that isn't set.
        let offered: BOOL = unsafe { msg_send![defaults(), boolForKey: key.as_objc_ptr()] };
        from_objc_bool(offered)
    }

    pub fn note_offered_default() {
        let key = NSString::from_str(OFFERED);
        // SAFETY: the defaults are live, and `-setBool:forKey:` copies the key.
        unsafe {
            let (): () = msg_send![defaults(), setBool: objc_bool(true), forKey: key.as_objc_ptr()];
        }
    }

    pub fn backing_scale() -> f32 {
        // SAFETY: `+screens` is an NSArray of NSScreens, each of which answers
        // `-backingScaleFactor`; Picha asks on the main thread, as AppKit wants.
        let most = unsafe {
            let screens: *mut AnyObject = msg_send![class!(NSScreen), screens];
            let count: usize = if screens.is_null() {
                0
            } else {
                msg_send![screens, count]
            };
            (0..count)
                .map(|i| {
                    let screen: *mut AnyObject = msg_send![screens, objectAtIndex: i];
                    let scale: f64 = msg_send![screen, backingScaleFactor];
                    scale
                })
                .fold(0.0, f64::max)
        };
        if most > 0.0 { most as f32 } else { 2.0 }
    }

    /// `NSWindowStyleMaskTitled | Closable | Miniaturizable | Resizable`: Picha's window.
    const TITLED_WINDOW: usize = 0b1111;

    pub fn room() -> Option<[f32; 2]> {
        let content = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 100.0));
        // SAFETY: `+mainScreen` is the screen with the key window or else the menu bar, or nil
        // with no screen; its `-visibleFrame` leaves out the menu bar and the Dock.
        // `+frameRectForContentRect:styleMask:` says how large a window is around content, here
        // how much taller its title bar makes it. Picha asks on the main thread, as AppKit wants.
        let (visible, frame) = unsafe {
            let screen: *mut AnyObject = msg_send![class!(NSScreen), mainScreen];
            if screen.is_null() {
                return None;
            }
            let visible: NSRect = msg_send![screen, visibleFrame];
            let frame: NSRect = msg_send![
                class!(NSWindow),
                frameRectForContentRect: content,
                styleMask: TITLED_WINDOW
            ];
            (visible, frame)
        };
        let title_bar = frame.size.height - content.size.height;
        Some([
            visible.size.width as f32,
            (visible.size.height - title_bar) as f32,
        ])
    }

    /// Where Picha's preferences remember whether the window floats on top.
    const FLOATS: &str = "FloatsOnTop";

    pub fn floats_on_top() -> bool {
        let key = NSString::from_str(FLOATS);
        // SAFETY: the defaults are live, and `-boolForKey:` reads NO for a key that isn't set.
        let on: BOOL = unsafe { msg_send![defaults(), boolForKey: key.as_objc_ptr()] };
        from_objc_bool(on)
    }

    pub fn note_floats_on_top(on: bool) {
        let key = NSString::from_str(FLOATS);
        // SAFETY: the defaults are live, and `-setBool:forKey:` copies the key.
        unsafe {
            let (): () = msg_send![defaults(), setBool: objc_bool(on), forKey: key.as_objc_ptr()];
        }
    }

    pub fn ask_to_be_default() -> bool {
        let app = crate::NAME;
        let dialog = MessageDialog::info(t!("default.question", app = app))
            .detail(t!("default.detail", app = app))
            .button(MessageButton::default_action(t!("default.use", app = app)))
            .button(MessageButton::cancel(t!("default.not_now")));
        dialog.show() == Some(0)
    }

    thread_local! {
        /// The icon for each menu item, by title. Only the main thread, where menus open, reads
        /// and writes it.
        pub static ICONS: RefCell<HashMap<String, Icon>> = RefCell::new(HashMap::new());
    }

    pub fn watch_menus() {
        // SAFETY: AppKit's constant, which the menu bar posts on the main thread as a menu
        // opens, before it shows.
        let opens = unsafe { NSMenuDidBeginTrackingNotification };
        observe(opens, "putting icons on the menu bar", |_| decorate());
    }

    pub fn leave_out_emoji_palette() {
        // AppKit's own, which it adds as the app finishes launching unless Picha's preferences
        // say not to. It reads them as macOS stores them, so a default only registered for the
        // run goes unseen.
        let key = NSString::from_str("NSDisabledCharacterPaletteMenuItem");
        // SAFETY: `+standardUserDefaults` returns the process's defaults, which live as long as
        // it does, and `-setBool:forKey:` copies the key.
        unsafe {
            let defaults: *mut AnyObject = msg_send![class!(NSUserDefaults), standardUserDefaults];
            let (): () = msg_send![defaults, setBool: objc_bool(true), forKey: key.as_objc_ptr()];
        }
        // Rune's: added with the Edit menu's other items as the first window opens, and kept
        // out as soon as it's in, before any key press can reach it.
        // SAFETY: AppKit's constant, posted by a menu on the main thread as it gains an item.
        let added = unsafe { NSMenuDidAddItemNotification };
        observe(added, "leaving Emoji & Symbols out", |note| {
            if let Some(object) = note.object() {
                // SAFETY: the object of `NSMenuDidAddItemNotification` is the menu.
                let menu: Retained<NSMenu> = unsafe { object.cast() };
                remove_emoji_palette(&menu);
            }
        });
    }

    /// Takes the items that bring up Emoji & Symbols out of `menu`.
    fn remove_emoji_palette(menu: &NSMenu) {
        let palette = sel!(orderFrontCharacterPalette:);
        for i in (0..menu.number_of_items()).rev() {
            let Some(item) = menu.item_at_index(i) else {
                continue;
            };
            // SAFETY: `-action` returns the item's selector, or none.
            let action: Option<Sel> = unsafe { msg_send![item.as_objc_ptr(), action] };
            if action == Some(palette) {
                menu.remove_item(&item);
            }
        }
    }

    /// Calls `f` with each notification `name` that's posted on the main thread, for as long as
    /// Picha runs. A panic in `f` stops there, and says what was `doing`.
    fn observe(name: *const AnyObject, doing: &'static str, f: impl Fn(&NSNotification) + 'static) {
        if !on_main_thread() {
            return;
        }
        let block = RcBlock::new(move |note: NonNull<NSNotification>| {
            // SAFETY: the center hands `f` a notification that's live while it runs.
            let note = unsafe { note.as_ref() };
            if panic::catch_unwind(AssertUnwindSafe(|| f(note))).is_err() {
                eprintln!("Picha: {doing} failed");
            }
        });
        let center = NSNotificationCenter::default_center();
        autoreleasepool(|| {
            // SAFETY: `name` is one of AppKit's constant NSStrings, posted on the main thread,
            // and `block` touches only main-thread state and catches panics. The center copies
            // `block`, and Picha observes for as long as it runs, so the observer token is
            // never handed back.
            unsafe {
                let name = NSString::retain_ptr(name);
                let token = center.add_observer_for_name(name.as_ref(), None, None, &block);
                std::mem::forget(token);
            }
        });
    }

    /// A menu item's title as the icons are looked up by. AppKit turns some spaces into others
    /// (German's no-break space before "…"), so any run of them counts as one plain space.
    pub fn key(title: &str) -> String {
        title.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Puts the icons on the items of every menu in the menu bar, as their titles say, and the
    /// app menu's last English words into the language Picha runs in.
    fn decorate() {
        autoreleasepool(|| {
            // SAFETY: on the main thread, where the menu bar posts its notification.
            let app = unsafe { NSApplication::shared_application() };
            if let Some(bar) = app.main_menu() {
                if let Some(first) = bar.item_at_index(0).and_then(|item| item.submenu()) {
                    translate_app_menu(&first);
                }
                ICONS.with(|icons| decorate_menu(&bar, &icons.borrow()));
            }
        });
    }

    /// Rune names About, Hide and Quit in the app menu in Picha's language, but leaves
    /// Services, Hide Others and Show All as AppKit made them, in English.
    fn translate_app_menu(menu: &NSMenu) {
        let english = [
            ("Services", key!("menu.services")),
            ("Hide Others", key!("menu.hide_others")),
            ("Show All", key!("menu.show_all")),
        ];
        for i in 0..menu.number_of_items() {
            let Some(item) = menu.item_at_index(i) else {
                continue;
            };
            let title = item.title().to_string();
            if let Some((_, word)) = english.iter().find(|(e, _)| *e == title) {
                item.set_title(&NSString::from_str(i18n::text(*word)));
            }
        }
    }

    fn decorate_menu(menu: &NSMenu, icons: &HashMap<String, Icon>) {
        for i in 0..menu.number_of_items() {
            let Some(item) = menu.item_at_index(i) else {
                continue;
            };
            if let Some(icon) = icons.get(&key(&item.title().to_string()))
                && let Some(image) = image(icon)
            {
                item.set_image(Some(&image));
            }
            if let Some(submenu) = item.submenu() {
                decorate_menu(&submenu, icons);
            }
        }
    }

    fn image(icon: &Icon) -> Option<Retained<NSImage>> {
        match icon {
            Icon::Symbol(name) => {
                let name = NSString::from_str(name);
                // SAFETY: `+imageWithSystemSymbolName:accessibilityDescription:` (macOS 11)
                // returns an autoreleased NSImage, or nil for a name it doesn't know.
                unsafe {
                    let image: *mut NSImage = msg_send![
                        class!(NSImage),
                        imageWithSystemSymbolName: name.as_objc_ptr(),
                        accessibilityDescription: ptr::null_mut::<AnyObject>()
                    ];
                    Retained::retain_raw(image)
                }
            }
            Icon::File(path) => {
                let path = NSString::from_str(path.to_str()?);
                let workspace = NSWorkspace::shared_workspace();
                // SAFETY: `-iconForFile:` returns an autoreleased NSImage, which is sized to a
                // menu item's 16 points.
                unsafe {
                    let image: *mut NSImage =
                        msg_send![workspace.as_objc_ptr(), iconForFile: path.as_objc_ptr()];
                    let image = Retained::retain_raw(image)?;
                    let (): () = msg_send![
                        image.as_objc_ptr(),
                        setSize: NSSize {
                            width: 16.0,
                            height: 16.0
                        }
                    ];
                    Some(image)
                }
            }
        }
    }
}
