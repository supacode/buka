//! The File menu: what it dims without a photo, and what it hands to macOS and its apps.

use std::path::{Path, PathBuf};

use rune::{FileDialogKind, Key, PathAction, PathRequest, TrashError};

use super::{Scratch, Window};
use crate::platform::apps::{IMAGE_CAPTURE, PREVIEW, SCREENSHOT};

/// What the File menu offers with no photo open, and with one.
const NEEDS_A_PHOTO: [&str; 7] = [
    "open-with",
    "finder",
    "trash",
    "export",
    "export-pdf",
    "share",
    "print",
];

#[test]
fn the_file_menu_dims_what_needs_a_photo() {
    let dir = Scratch::new("menu");
    let mut w = Window::open(None);
    for id in ["open", "import-camera", "import-scanner", "screenshot"] {
        assert!(w.enabled(id), "{id} needs no photo");
    }
    for id in NEEDS_A_PHOTO.into_iter().chain(["recent-clear"]) {
        assert!(!w.enabled(id), "{id} waits for a photo");
    }
    w.drop_on(dir.photo("a.png", 8, 8));
    for id in NEEDS_A_PHOTO.into_iter().chain(["recent-clear"]) {
        assert!(w.enabled(id), "{id} is there for the photo");
    }
}

#[test]
fn the_apps_that_open_photos_finder_and_macos_own_apps_take_over() {
    let dir = Scratch::new("handoff");
    let path = dir.photo("a.png", 8, 8);
    let mut w = Window::open(Some(path.clone()));

    assert_eq!(w.item("open-with-0").title(), "Preview");
    w.choose("open-with-0");
    let asked = w.rt.take_open_with_requests();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].application, Path::new(PREVIEW));
    assert_eq!(asked[0].paths, std::slice::from_ref(&path));

    w.choose("finder");
    w.choose("import-camera");
    w.choose("import-scanner");
    w.choose("screenshot");
    let request = |path: &Path, action| PathRequest {
        path: path.to_path_buf(),
        action,
    };
    assert_eq!(
        w.rt.take_path_requests(),
        [
            request(&path, PathAction::Reveal),
            request(Path::new(IMAGE_CAPTURE), PathAction::Open),
            request(Path::new(IMAGE_CAPTURE), PathAction::Open),
            request(Path::new(SCREENSHOT), PathAction::Open),
        ]
    );
}

#[test]
fn print_hands_the_photo_to_preview() {
    let dir = Scratch::new("print");
    let path = dir.photo("a.png", 8, 8);
    let mut w = Window::open(Some(path.clone()));
    w.choose("print");
    crate::platform::appkit::PRINTED.with(|printed| {
        assert_eq!(*printed.borrow(), [(PathBuf::from(PREVIEW), path)]);
    });
}

#[test]
fn share_offers_the_photo_to_the_share_sheet() {
    let dir = Scratch::new("share");
    let mut w = Window::open(Some(dir.photo("a.png", 8, 8)));
    assert!(w.rt.resolve_share(Ok(None)).is_err(), "no sheet is up yet");
    w.choose("share");
    w.rt.resolve_share(Ok(None)).expect("the share sheet is up");
    w.settle();
}

#[test]
fn move_to_trash_shows_the_next_photo_then_the_one_before() {
    let dir = Scratch::new("trash");
    for name in ["a.png", "b.png", "c.png"] {
        dir.photo(name, 8, 8);
    }
    let mut w = Window::open(Some(dir.0.join("b.png")));
    let trash = |w: &mut Window, name: &str| {
        w.choose("trash");
        let asked = w.rt.take_trash_requests();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].paths, [dir.0.join(name)]);
        w.rt.complete_trash(asked[0].id, Ok(()));
        w.settle();
    };

    trash(&mut w, "b.png");
    assert_eq!(w.showing().as_deref(), Some("c.png"));
    assert_eq!(w.place(), Some((2, 2)));

    trash(&mut w, "c.png");
    assert_eq!(
        w.showing().as_deref(),
        Some("a.png"),
        "the last goes back one"
    );
    assert_eq!(w.place(), Some((1, 1)));

    trash(&mut w, "a.png");
    assert_eq!(w.showing(), None);
    assert!(w.shows("open"));
    assert!(!w.enabled("trash"));
}

#[test]
fn a_photo_the_trash_refuses_stays_with_a_notice_that_goes() {
    let dir = Scratch::new("trash-refused");
    let mut w = Window::open(Some(dir.photo("a.png", 8, 8)));
    w.choose("trash");
    let asked = w.rt.take_trash_requests();
    w.rt.complete_trash(asked[0].id, Err(TrashError::Failed("locked".into())));
    w.settle();
    assert_eq!(w.showing().as_deref(), Some("a.png"));
    assert!(w.shows("notice"));
    assert!(
        w.notice()
            .unwrap()
            .contains("couldn’t be moved to the Trash")
    );

    w.rt.frame(5.0);
    w.rt.frame(1.0 / 60.0);
    assert!(!w.shows("notice"));
}

#[test]
fn export_writes_a_copy_in_the_format_picked() {
    let dir = Scratch::new("export");
    let mut w = Window::open(Some(dir.photo("a.png", 8, 6)));

    w.choose("export");
    let (kind, options) = w.rt.file_dialog().expect("a Save dialog");
    assert_eq!(kind, FileDialogKind::Save);
    assert_eq!(options.file_name.as_deref(), Some("a.jpg"));
    let formats: Vec<&str> = options.filters.iter().map(|(f, _)| f.as_str()).collect();
    assert_eq!(formats, ["JPEG", "HEIC", "PNG", "TIFF"]);
    let jpeg = dir.0.join("a.jpg");
    w.rt.resolve_file_dialog(Some(jpeg.clone())).unwrap();
    w.settle();
    assert_eq!(&std::fs::read(&jpeg).unwrap()[..3], [0xFF, 0xD8, 0xFF]);
    assert_eq!(w.notice().as_deref(), Some("Exported “a.jpg”"));
    assert_eq!(w.place(), Some((2, 2)), "the copy is in the folder too");

    w.choose("export-pdf");
    let (_, options) = w.rt.file_dialog().expect("a Save dialog");
    assert_eq!(options.file_name.as_deref(), Some("a.pdf"));
    let pdf = dir.0.join("a.pdf");
    w.rt.resolve_file_dialog(Some(pdf.clone())).unwrap();
    w.settle();
    assert_eq!(&std::fs::read(&pdf).unwrap()[..4], b"%PDF");

    w.choose("export");
    w.rt.resolve_file_dialog(Some(dir.0.join("a.doc"))).unwrap();
    w.settle();
    assert!(w.notice().unwrap().starts_with("Couldn’t export"));
}

#[test]
fn open_recent_lists_what_was_opened_newest_first() {
    let dir = Scratch::new("recent");
    let (a, b) = (dir.photo("a.png", 8, 8), dir.photo("b.png", 8, 8));
    let mut w = Window::open(None);
    w.drop_on(a.clone());
    w.drop_on(b.clone());
    w.press(Key::Left);
    assert_eq!(
        w.rt.state.recent(),
        [b.clone(), a.clone()],
        "a step isn't an open"
    );
    assert_eq!(w.item("recent-0").title(), "b.png");

    w.press(Key::Right);
    w.choose("recent-1");
    assert_eq!(w.showing().as_deref(), Some("a.png"));
    assert_eq!(w.rt.state.recent(), [a, b]);

    w.choose("recent-clear");
    assert!(w.rt.state.recent().is_empty());
    assert!(!w.enabled("recent-clear"));
}

#[test]
fn every_menu_item_has_an_icon_but_the_toolbars_as_in_preview() {
    let dir = Scratch::new("icons");
    let w = Window::open(Some(dir.photo("a.png", 8, 8)));
    let (items, icons) = crate::menu::items(&w.rt.state.menu_shape());
    let titles: Vec<&str> = icons.iter().map(|(title, _)| title.as_str()).collect();
    for item in items.iter().filter(|item| !item.is_separator()) {
        assert_eq!(
            titles.contains(&item.title()),
            item.item_id() != "toolbar",
            "{} has an icon",
            item.title()
        );
    }
    assert!(
        titles.contains(&"a.png"),
        "a recent photo shows its own icon"
    );
    assert!(titles.contains(&"Preview"), "so does an app it opens with");
}
