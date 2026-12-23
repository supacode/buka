//! Stepping through the folder the photo is in, and how each photo arrives on screen.

use rune::Key;

use super::{Scratch, Window, names};

#[test]
fn the_arrow_keys_step_through_the_folder_in_finders_order() {
    let dir = Scratch::new("arrows");
    for name in ["2.png", "10.png", "a.png", ".hidden.png"] {
        dir.photo(name, 8, 8);
    }
    dir.file("notes.txt", b"not a photo");
    let mut w = Window::open(Some(dir.0.join("10.png")));
    assert_eq!(
        w.place(),
        Some((2, 3)),
        "hidden files and notes aren't photos"
    );
    assert!(w.shows("counter"));

    w.press(Key::Right);
    assert_eq!(w.showing().as_deref(), Some("a.png"));
    w.press(Key::Right);
    assert_eq!(
        w.showing().as_deref(),
        Some("a.png"),
        "the last photo stays"
    );
    assert_eq!(w.place(), Some((3, 3)));

    w.press(Key::Left);
    w.press(Key::Left);
    assert_eq!(w.showing().as_deref(), Some("2.png"));
    w.press(Key::Left);
    assert_eq!(
        w.showing().as_deref(),
        Some("2.png"),
        "the first photo stays"
    );
    assert!(w.shows("photo"));
}

#[test]
fn the_docks_buttons_step_and_do_nothing_past_either_end() {
    let dir = Scratch::new("dock");
    dir.photo("a.png", 8, 8);
    let mut w = Window::open(Some(dir.photo("b.png", 16, 8)));
    assert!(w.shows("dock"));

    w.click("next");
    assert_eq!(w.showing().as_deref(), Some("b.png"));
    w.click("previous");
    assert_eq!(w.showing().as_deref(), Some("a.png"));
    assert_eq!(w.size(), Some([8, 8]));
    w.click("previous");
    assert_eq!(w.showing().as_deref(), Some("a.png"));
    assert_eq!(w.place(), Some((1, 2)));
}

#[test]
fn the_photos_either_side_are_decoded_ahead() {
    let dir = Scratch::new("ahead");
    for name in ["1.png", "2.png", "3.png", "4.png", "5.png"] {
        dir.photo(name, 8, 8);
    }
    let mut w = Window::open(Some(dir.0.join("2.png")));
    assert_eq!(names(w.rt.state.loaded()), ["1.png", "2.png", "3.png"]);
    w.press(Key::Right);
    assert_eq!(
        names(w.rt.state.loaded()),
        ["2.png", "3.png", "4.png"],
        "the one left behind is let go"
    );
}

#[test]
fn opening_a_photo_in_another_folder_steps_through_that_one() {
    let (one, two) = (Scratch::new("folder-one"), Scratch::new("folder-two"));
    one.photo("a.png", 8, 8);
    let mut w = Window::open(Some(one.photo("b.png", 8, 8)));
    assert_eq!(w.place(), Some((2, 2)));

    for name in ["x.png", "y.png", "z.png"] {
        two.photo(name, 8, 8);
    }
    w.drop_on(two.0.join("x.png"));
    assert_eq!(w.place(), Some((1, 3)));
    w.press(Key::Right);
    assert_eq!(w.showing().as_deref(), Some("y.png"));
}

#[test]
fn heic_photos_step_like_any_other() {
    let dir = Scratch::new("heic-folder");
    dir.heic("IMG_0001.HEIC", 64, 48, 1);
    dir.photo("IMG_0002.png", 8, 8);
    let mut w = Window::open(Some(dir.0.join("IMG_0002.png")));
    w.press(Key::Left);
    assert_eq!(w.showing().as_deref(), Some("IMG_0001.HEIC"));
    assert_eq!(w.size(), Some([64, 48]));
}

/// Where the photo shown `back` photos ago is drawn, `[x, y, w, h]`, and how opaque, as of the
/// last frame: the one on screen at 0, the one it took the place of at 1.
fn drawn(w: &Window, back: u64) -> Option<([f32; 4], f32)> {
    let (_, shown) = w.rt.state.arrival();
    w.rt.presented(&format!("shown-{}/photo", shown - back))
}

/// A wide photo and a tall one beside it, in a window showing the wide one: fitted, the wide one
/// fills the stage across, `[0, 100, 960, 480]`, and the tall one down, `[310, 0, 340, 680]`.
fn wide_then_tall(dir: &Scratch) -> Window {
    dir.photo("b-tall.png", 1000, 2000);
    let mut w = Window::open(Some(dir.photo("a-wide.png", 2000, 1000)));
    w.settle_ahead();
    w
}

fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 0.5)
}

#[test]
fn the_next_photo_slides_in_from_the_right_as_the_one_before_leaves_left() {
    let dir = Scratch::new("slide-next");
    let mut w = wide_then_tall(&dir);
    w.rt.key(rune::KeyEvent {
        key: Key::Right,
        mods: rune::Mods::default(),
    });
    w.rt.frame(1.0 / 60.0);
    w.rt.frame(1.0 / 60.0);

    let ([x, y, width, height], opacity) = drawn(&w, 0).expect("the tall photo is drawn");
    assert!(x > 310.0 + 1.0, "it comes in from the right: at {x}");
    assert_eq!(
        [y, width, height],
        [0.0, 340.0, 680.0],
        "at its own size: no morph"
    );
    assert_eq!(opacity, 1.0, "a slide, not a fade");
    let ([x, y, width, height], opacity) = drawn(&w, 1).expect("the wide photo is leaving");
    assert!(x < -1.0, "it leaves to the left: at {x}");
    assert_eq!([y, width, height], [100.0, 960.0, 480.0], "at its own size");
    assert_eq!(opacity, 1.0);

    w.wait(1.0);
    let (rect, _) = drawn(&w, 0).unwrap();
    assert!(near(rect, [310.0, 0.0, 340.0, 680.0]), "{rect:?}");
    assert_eq!(drawn(&w, 1), None, "the one before has gone");
}

#[test]
fn the_photo_before_slides_in_from_the_left() {
    let dir = Scratch::new("slide-previous");
    let mut w = wide_then_tall(&dir);
    w.press(Key::Right);
    w.wait(1.0);
    w.rt.key(rune::KeyEvent {
        key: Key::Left,
        mods: rune::Mods::default(),
    });
    w.rt.frame(1.0 / 60.0);
    w.rt.frame(1.0 / 60.0);

    let ([x, ..], _) = drawn(&w, 0).expect("the wide photo is drawn");
    assert!(x < -1.0, "it comes in from the left: at {x}");
    let ([x, ..], _) = drawn(&w, 1).expect("the tall photo is leaving");
    assert!(x > 310.0 + 1.0, "it leaves to the right: at {x}");
}

#[test]
fn a_photo_opened_anew_is_simply_there() {
    let dir = Scratch::new("slide-open");
    let mut w = wide_then_tall(&dir);
    let at = w.rt.find("window");
    w.rt.drop_files(vec![dir.0.join("b-tall.png")], at);
    w.rt.frame(1.0 / 60.0);
    w.rt.frame(1.0 / 60.0);
    let (rect, opacity) = drawn(&w, 0).expect("the tall photo is drawn");
    assert!(near(rect, [310.0, 0.0, 340.0, 680.0]), "{rect:?}");
    assert_eq!(opacity, 1.0);
    assert_eq!(drawn(&w, 1), None, "the one before has gone at once");
}

#[test]
fn leaving_the_contact_sheet_shows_the_photo_without_sliding_it_in() {
    let dir = Scratch::new("slide-sheet");
    let mut w = wide_then_tall(&dir);
    w.press(Key::Right);
    w.wait(1.0);
    w.choose("contact-sheet");
    w.rt.key(rune::KeyEvent {
        key: Key::Escape,
        mods: rune::Mods::default(),
    });
    w.rt.frame(1.0 / 60.0);
    w.rt.frame(1.0 / 60.0);
    let (rect, _) = drawn(&w, 0).expect("the tall photo is drawn");
    assert!(near(rect, [310.0, 0.0, 340.0, 680.0]), "{rect:?}");
}
