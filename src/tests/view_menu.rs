//! The View menu and what it shares with the dock and the trackpad: zoom, the sidebar, the
//! contact sheet, the toolbar, the slideshow, full screen and Float on Top; and Escape, which
//! backs out of them and then closes the window.

use rune::{Key, KeyEvent, Mods, WheelEvent};

use super::{STAGE, Scratch, Window, close};
use crate::app::{App, Sidebar};
use crate::library::thumbs::Thumb;
use crate::platform::appkit;
use crate::zoom::{self, Zoom};

#[test]
fn the_view_menu_zooms_the_photo_and_fits_it_again() {
    let dir = Scratch::new("zoom-menu");
    let photo = [2000.0, 1000.0];
    dir.photo("wider.png", 3000, 1000);
    let mut w = Window::open(Some(dir.photo("wide.png", 2000, 1000)));
    assert_eq!(w.zoom(), Zoom::Fit, "a photo opens fitted");
    assert!(w.checked("zoom-to-fit"));

    w.choose("actual-size");
    assert_eq!(w.scale(photo), 1.0);
    assert!(!w.checked("zoom-to-fit"));
    w.choose("zoom-in");
    assert!(close(w.scale(photo), zoom::STEP));
    w.choose("zoom-out");
    w.choose("zoom-out");
    assert!(close(w.scale(photo), 1.0 / zoom::STEP));
    w.choose("zoom-to-fit");
    assert_eq!(w.zoom(), Zoom::Fit);
    assert!(w.checked("zoom-to-fit"));

    w.choose("zoom-in");
    w.press(Key::Right);
    assert_eq!(w.zoom(), Zoom::Fit, "the next photo opens fitted too");
}

#[test]
fn the_dock_zooms_as_the_menu_does_and_command_equals_zooms_in() {
    let dir = Scratch::new("zoom-dock");
    let photo = [2000.0, 1000.0];
    let mut w = Window::open(Some(dir.photo("wide.png", 2000, 1000)));
    let fitted = zoom::fit(STAGE, photo);
    w.click("zoom-in");
    assert!(close(w.scale(photo), fitted * zoom::STEP));
    w.click("zoom-out");
    assert_eq!(w.zoom(), Zoom::Fit, "back where it was, it's fitted");
    w.rt.key(KeyEvent {
        key: Key::Command('='),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    });
    w.settle();
    assert!(close(w.scale(photo), fitted * zoom::STEP), "⌘= zooms in");
}

#[test]
fn zoomed_a_round_button_beside_the_dock_fits_the_photo_again() {
    let dir = Scratch::new("zoom-reset");
    let mut w = Window::open(Some(dir.photo("wide.png", 2000, 1000)));
    assert!(!w.shows("zoom-reset"), "fitted, there's nothing to reset");
    let (dock, _) = w.rt.presented("dock").expect("the dock is drawn");
    w.click("zoom-in");
    assert!(w.shows("zoom-reset"), "zoomed, the button shows");
    let (still, _) = w.rt.presented("dock").expect("the dock is drawn");
    assert!(
        dock.iter().zip(&still).all(|(a, b)| (a - b).abs() < 0.5),
        "the dock stays where it was: {dock:?}, not {still:?}"
    );
    w.click("zoom-reset");
    assert_eq!(w.zoom(), Zoom::Fit);
    assert!(!w.shows("zoom-reset"), "fitted again, it goes");
    w.choose("actual-size");
    assert!(w.shows("zoom-reset"), "Actual Size is zoomed too");
}

#[test]
fn with_nothing_to_zoom_the_zoom_items_are_dimmed_and_the_dock_has_none() {
    let mut w = Window::open(None);
    for id in [
        "actual-size",
        "zoom-to-fit",
        "zoom-in",
        "zoom-out",
        "slideshow",
    ] {
        assert!(!w.enabled(id), "{id} is dimmed");
    }
    for id in [
        "sidebar-hide",
        "sidebar-thumbnails",
        "contact-sheet",
        "toolbar",
        "full-screen",
    ] {
        assert!(w.enabled(id), "{id} isn't");
    }
    assert!(!w.shows("zoom-in"));
    assert!(!w.shows("zoom-reset"));
    w.choose("contact-sheet");
    assert!(
        w.shows("empty"),
        "with no photo, the sheet has nothing to show"
    );
}

#[test]
fn a_pinch_zooms_about_the_fingers_and_scrolling_and_dragging_move_the_photo() {
    let dir = Scratch::new("zoom-pinch");
    let photo = [2000.0, 1000.0];
    let mut w = Window::open(Some(dir.photo("wide.png", 2000, 1000)));
    let fitted = zoom::fit(STAGE, photo);
    let middle = (STAGE[0] / 2.0, STAGE[1] / 2.0);

    w.pinch(1.0, middle);
    assert!(close(w.scale(photo), fitted * 2.0));
    assert_eq!(
        w.rt.find("photo"),
        Some(middle),
        "about the fingers, in the middle"
    );

    w.rt.wheel_event(WheelEvent::new(-100.0, 0.0).at(middle.0, middle.1));
    w.settle();
    assert_eq!(w.rt.find("photo"), Some((middle.0 - 100.0, middle.1)));
    // The photo is 1920 points wide on a stage of 960, so it goes no further than 480 either
    // way, where its edge meets the stage's.
    w.rt.wheel_event(WheelEvent::new(-1000.0, 0.0).at(middle.0, middle.1));
    w.settle();
    assert_eq!(w.rt.find("photo"), Some((middle.0 - 480.0, middle.1)));

    w.rt.pointer_down(200.0, 300.0);
    for x in [250.0, 350.0, 450.0, 500.0] {
        w.rt.frame(1.0 / 60.0);
        w.rt.pointer_move(x, 300.0);
    }
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_up(500.0, 300.0);
    w.settle();
    assert_eq!(w.rt.find("photo"), Some((middle.0 - 180.0, middle.1)));

    w.pinch(-0.9, middle);
    assert_eq!(
        w.zoom(),
        Zoom::Fit,
        "let go smaller than fitted, it's fitted again"
    );

    w.rt.smart_magnify(middle.0, middle.1);
    w.settle();
    assert_eq!(
        w.scale(photo),
        1.0,
        "a double tap with two fingers shows it actual size"
    );
    w.rt.smart_magnify(middle.0, middle.1);
    w.settle();
    assert_eq!(w.zoom(), Zoom::Fit, "and another fits it again");
}

#[test]
fn the_sidebar_shows_the_folder_as_thumbnails_to_pick_from() {
    let dir = Scratch::new("sidebar");
    let a = dir.photo("a.png", 40, 30);
    dir.photo("b.png", 40, 30);
    dir.photo("c.png", 30, 40);
    let mut w = Window::open(Some(a));
    assert!(!w.shows("sidebar"));
    assert!(w.checked("sidebar-hide"));

    w.choose("sidebar-thumbnails");
    assert!(w.shows("sidebar"));
    assert!(w.checked("sidebar-thumbnails") && !w.checked("sidebar-hide"));
    for name in ["a.png", "b.png", "c.png"] {
        let thumb = w.rt.state.thumb(&dir.0.join(name));
        assert!(
            matches!(thumb, Some(Thumb::Made(image)) if image.size().is_some()),
            "{name} has a thumbnail"
        );
    }
    let (stage_x, _) = w.rt.find("stage").unwrap();
    assert!(stage_x > STAGE[0] / 2.0, "the photo moves over for it");

    w.click("thumb-2");
    assert_eq!(w.showing().as_deref(), Some("c.png"));
    assert_eq!(w.place(), Some((3, 3)));

    w.choose("sidebar-hide");
    assert!(!w.shows("sidebar"));
    assert_eq!(w.rt.find("stage"), Some((STAGE[0] / 2.0, STAGE[1] / 2.0)));
}

#[test]
fn the_contact_sheet_takes_the_photos_place_until_one_is_picked() {
    let dir = Scratch::new("sheet");
    let a = dir.photo("a.png", 40, 30);
    dir.photo("b.png", 40, 30);
    let mut w = Window::open(Some(a));

    w.choose("contact-sheet");
    assert!(w.shows("sheet") && w.shows("cell-1"));
    assert!(!w.shows("photo") && !w.shows("dock"));
    assert!(w.checked("contact-sheet"));
    assert!(!w.enabled("zoom-in"), "there's no photo up to zoom");
    w.click("cell-1");
    assert_eq!(w.showing().as_deref(), Some("b.png"));
    assert!(!w.shows("sheet") && w.shows("photo"));
    assert!(w.checked("sidebar-hide"), "back to how it was before");

    w.choose("contact-sheet");
    w.press(Key::Escape);
    assert!(!w.shows("sheet"), "Escape leaves it too");

    w.choose("sidebar-thumbnails");
    w.choose("contact-sheet");
    assert!(!w.shows("sidebar"));
    w.click("cell-0");
    assert_eq!(w.rt.state.sidebar(), Sidebar::Thumbnails);
    assert!(
        w.shows("sidebar"),
        "picked from the sheet, the thumbnails come back"
    );
}

#[test]
fn hide_toolbar_hides_the_dock_and_show_toolbar_brings_it_back() {
    let dir = Scratch::new("toolbar");
    let mut w = Window::open(Some(dir.photo("a.png", 8, 8)));
    assert!(w.shows("dock"));
    assert_eq!(w.item("toolbar").title(), "Hide Toolbar");
    w.choose("toolbar");
    assert!(!w.shows("dock"));
    assert_eq!(w.item("toolbar").title(), "Show Toolbar");
    w.choose("toolbar");
    assert!(w.shows("dock"));
}

#[test]
fn a_slideshow_shows_each_photo_in_turn_and_round_again_until_escape() {
    let dir = Scratch::new("slideshow");
    dir.photo("a.png", 8, 8);
    let b = dir.photo("b.png", 8, 8);
    dir.photo("c.png", 8, 8);
    let mut w = Window::open(Some(b));
    w.choose("zoom-in");

    w.choose("slideshow");
    assert!(w.rt.state.in_slideshow());
    assert!(w.shows("slideshow") && !w.shows("dock"));
    assert_eq!(w.zoom(), Zoom::Fit);
    w.rt.set_full_screen(true);
    w.wait(1.0);
    assert_eq!(w.showing().as_deref(), Some("b.png"));
    w.wait(3.5);
    assert_eq!(w.showing().as_deref(), Some("c.png"));
    w.wait(4.5);
    assert_eq!(
        w.showing().as_deref(),
        Some("a.png"),
        "after the last, the first"
    );

    w.press(Key::Escape);
    assert!(!w.rt.state.in_slideshow());
    assert!(w.shows("dock"));
}

#[test]
fn leaving_full_screen_ends_the_slideshow() {
    let dir = Scratch::new("slideshow-exit");
    let mut w = Window::open(Some(dir.photo("a.png", 8, 8)));
    assert_eq!(w.item("full-screen").title(), "Enter Full Screen");
    w.choose("slideshow");
    w.rt.set_full_screen(true);
    w.settle();
    assert_eq!(w.item("full-screen").title(), "Exit Full Screen");
    assert!(w.rt.state.in_slideshow());
    w.rt.set_full_screen(false);
    w.settle();
    assert!(!w.rt.state.in_slideshow());
    assert!(w.shows("photo"));
}

#[test]
fn escape_backs_out_of_one_thing_at_a_time_and_then_closes_the_window() {
    let dir = Scratch::new("escape");
    dir.photo("a.png", 8, 8);
    let mut w = Window::open(Some(dir.photo("b.png", 8, 8)));

    w.choose("slideshow");
    assert_eq!(w.escape(), None);
    assert!(!w.rt.state.in_slideshow(), "the slideshow ends first");

    w.choose("contact-sheet");
    assert_eq!(w.escape(), None);
    assert!(!w.shows("sheet"), "then the contact sheet goes");

    w.rt.set_full_screen(true);
    w.settle();
    assert_eq!(w.escape(), None, "then full screen ends");
    w.rt.set_full_screen(false);
    w.settle();

    assert_eq!(w.escape(), None, "and then the window fades out");
    assert!(!w.closes_by(0.1), "while it fades, it stays");
    assert_eq!(w.escape(), None, "Escape again changes nothing");
    assert!(
        w.closes_by(0.25),
        "faded, it closes, and Picha quits with it"
    );
}

#[test]
fn escape_closes_a_window_with_no_photo_too() {
    let mut w = Window::open(None);
    assert_eq!(w.escape(), None);
    assert!(w.closes_by(0.25));
}

#[test]
fn float_on_top_floats_the_window_and_holds_for_the_next_photo() {
    let dir = Scratch::new("on-top");
    let mut w = Window::open(Some(dir.photo("a.png", 8, 8)));
    assert!(!w.checked("float-on-top"), "off at first");

    w.choose("float-on-top");
    assert!(w.checked("float-on-top"));
    assert!(
        appkit::FLOATS_ON_TOP.get(),
        "Picha's preferences remember it"
    );
    assert!(
        App::new(None, crate::SIZE).menu_shape().on_top,
        "the next window floats too"
    );

    w.choose("float-on-top");
    assert!(!w.checked("float-on-top"));
    assert!(!appkit::FLOATS_ON_TOP.get());
}

#[test]
fn zoomed_in_a_cameras_photo_is_decoded_whole_in_place() {
    let dir = Scratch::new("camera-zoom");
    let mut w = Window::open(Some(dir.jpeg("DSC_0001.JPG", 3000, 1000)));
    assert_eq!(w.decoded(), Some([1920, 640]));
    let shown = w.rt.state.shown();

    w.choose("actual-size");
    assert_eq!(
        w.decoded(),
        Some([3000, 1000]),
        "every pixel, at a point to a pixel"
    );
    assert_eq!(w.rt.state.shown(), shown, "the same photo, simply sharper");

    w.choose("zoom-to-fit");
    assert_eq!(
        w.decoded(),
        Some([3000, 1000]),
        "fitted again, it isn't decoded over for a photo less than twice the stage"
    );
}
