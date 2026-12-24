//! Opening photos: at launch, from the Open dialog, dropped on the window or handed over by
//! macOS; and those that won't open.

use rune::Key;

use super::{Scratch, Window};
use crate::app;
use crate::platform::appkit;

#[test]
fn with_no_photo_it_offers_to_open_one() {
    let w = Window::open(None);
    assert!(w.shows("open"));
    assert!(!w.shows("photo"));
    assert!(!w.shows("dock"));
}

#[test]
fn a_photo_named_at_launch_fills_the_window() {
    let dir = Scratch::new("launch");
    let w = Window::open(Some(dir.photo("sunset.png", 40, 30)));
    assert_eq!(w.size(), Some([40, 30]));
    assert!(w.shows("photo"));
    assert!(!w.shows("open"));
}

#[test]
fn the_open_button_asks_for_a_photo_and_shows_the_one_picked() {
    let dir = Scratch::new("dialog");
    let path = dir.photo("lake.png", 12, 20);
    let mut w = Window::open(None);
    w.rt.click("open");
    w.rt.frame(1.0 / 60.0);
    let (_, options) = w.rt.file_dialog().expect("an Open dialog");
    assert_eq!(
        options.title, "Open",
        "the dialog takes macOS's word for it"
    );
    w.rt.resolve_file_dialog(Some(path)).unwrap();
    w.settle();
    assert_eq!(w.size(), Some([12, 20]));
    assert!(w.shows("photo"));
}

#[test]
fn a_photo_dropped_on_the_window_replaces_the_one_open() {
    let dir = Scratch::new("drop");
    let mut w = Window::open(Some(dir.photo("first.png", 10, 10)));
    let second = dir.photo("second.png", 30, 5);
    let at = w.rt.find("window");

    w.rt.drag_files(vec![second.clone()], at);
    w.rt.frame(1.0 / 60.0);
    assert!(w.shows("drop-ring"), "the window lights up under the drag");

    w.drop_on(second);
    assert!(!w.shows("drop-ring"));
    assert_eq!(w.size(), Some([30, 5]));
}

#[test]
fn files_that_arent_photos_are_not_taken() {
    let mut w = Window::open(None);
    w.drop_on("notes.txt".into());
    assert_eq!(w.showing(), None);
    assert!(w.shows("open"));
}

#[test]
fn a_photo_that_wont_decode_says_so() {
    let dir = Scratch::new("broken");
    let w = Window::open(Some(dir.file("broken.jpg", b"not a photo")));
    assert!(w.shows("failed"));
    assert!(!w.shows("photo"));
}

#[test]
fn a_heic_photo_opens_upright() {
    let dir = Scratch::new("heic");
    // Taken with the phone on its side: stored 64 wide, shown 64 tall.
    let w = Window::open(Some(dir.heic("IMG_0001.HEIC", 64, 48, 6)));
    assert!(w.shows("photo"));
    assert_eq!(w.size(), Some([48, 64]));
}

#[test]
fn a_heic_that_isnt_one_says_so() {
    let dir = Scratch::new("heic-broken");
    let w = Window::open(Some(dir.file("broken.heic", b"not a photo")));
    assert!(w.shows("failed"));
}

#[test]
fn photos_macos_hands_over_are_opened() {
    let dir = Scratch::new("handed");
    let (a, b) = (dir.photo("a.png", 8, 8), dir.photo("b.png", 8, 8));
    let mut w = Window::open(None);
    w.rt.update(|s, tx| s.open_files(&[a, b], tx));
    w.settle();
    assert_eq!(w.showing().as_deref(), Some("a.png"));
    assert_eq!(w.place(), Some((1, 2)));
}

#[test]
fn a_cameras_photo_is_decoded_only_as_large_as_the_window_shows_it() {
    let dir = Scratch::new("camera");
    // The stage is 960 by 680 points, 1920 by 1360 pixels on a Retina screen.
    let w = Window::open(Some(dir.jpeg("DSC_0001.JPG", 3000, 1000)));
    assert!(w.shows("photo"));
    assert_eq!(w.size(), Some([3000, 1000]), "its own size");
    assert_eq!(
        w.decoded(),
        Some([1920, 640]),
        "fitted to the stage's pixels"
    );
}

/// A MacBook's screen, less the menu bar, the Dock and a window's title bar.
const ROOM: [f32; 2] = [1512.0, 859.0];

#[test]
fn a_photo_opens_its_window_in_its_shape_as_large_as_the_screen_has_room_for() {
    // 2540 by 1520 points at 72 dots an inch, wider than the screen: as large as fits.
    assert_eq!(
        app::window_for([2540.0, 1520.0], ROOM, 0.0),
        (1292.0, 773.0)
    );
    // With room to spare, as large as it's meant to be.
    assert_eq!(app::window_for([800.0, 450.0], ROOM, 0.0), (800.0, 450.0));
    // The sidebar beside it, too.
    assert_eq!(app::window_for([800.0, 450.0], ROOM, 169.0), (969.0, 450.0));
    // Something tiny, in as small a window as there can be.
    assert_eq!(app::window_for([40.0, 30.0], ROOM, 0.0), crate::MIN_SIZE);
}

#[test]
fn a_photo_dropped_on_the_window_shapes_it_and_stepping_on_keeps_it() {
    let dir = Scratch::new("shape");
    let wide = dir.photo("a-wide.png", 2540, 1520);
    dir.photo("b-tall.png", 1000, 2000);
    appkit::ROOM.set(Some(ROOM));
    let mut w = Window::open(None);
    w.drop_on(wide);
    // What's asked of the window, as macOS would be asked to resize it.
    let asked = w.rt.host.window_frame.take().expect("the window is shaped");
    assert_eq!(asked.size, Some((1292.0, 773.0)), "wide, as the photo is");
    assert!(
        !asked.animate,
        "simply that size, as the photo is simply there"
    );
    assert!(
        asked.center,
        "the window's first photo opens it in the middle of the screen"
    );
    w.press(Key::Right);
    assert_eq!(w.showing().as_deref(), Some("b-tall.png"));
    assert!(
        w.rt.host.window_frame.is_none(),
        "stepping on keeps the window as it was"
    );
}
