//! Dropping a folder on the window, or photos and folders together, to browse by themselves.

use rune::Key;

use super::{Scratch, Window};

#[test]
fn a_folder_dropped_is_browsed_from_its_first_photo() {
    let (before, trip) = (Scratch::new("drop-before"), Scratch::new("drop-trip"));
    let mut w = Window::open(Some(before.photo("old.png", 8, 8)));
    for name in ["b.png", "a.png", "c.png"] {
        trip.photo(name, 8, 8);
    }
    trip.file("notes.txt", b"not a photo");
    std::fs::create_dir(trip.0.join("inside")).unwrap();
    trip.photo("inside/deeper.png", 8, 8);

    let at = w.rt.find("window");
    w.rt.drag_files(vec![trip.0.clone()], at);
    w.rt.frame(1.0 / 60.0);
    assert!(w.shows("drop-ring"), "the window takes a folder");

    w.drop_all(vec![trip.0.clone()]);
    assert_eq!(w.showing().as_deref(), Some("a.png"), "in Finder's order");
    assert_eq!(w.place(), Some((1, 3)), "the folder's own photos only");
    w.press(Key::Right);
    assert_eq!(w.showing().as_deref(), Some("b.png"));
}

#[test]
fn photos_dropped_together_are_browsed_by_themselves_in_the_order_they_came() {
    let dir = Scratch::new("drop-group");
    for name in ["a.png", "b.png", "c.png", "d.png"] {
        dir.photo(name, 8, 8);
    }
    let mut w = Window::open(None);
    w.drop_all(vec![dir.0.join("c.png"), dir.0.join("a.png")]);
    assert_eq!(w.showing().as_deref(), Some("c.png"));
    assert_eq!(w.place(), Some((1, 2)), "not the rest of their folder");

    w.press(Key::Right);
    assert_eq!(w.showing().as_deref(), Some("a.png"));
    w.press(Key::Right);
    assert_eq!(
        w.showing().as_deref(),
        Some("a.png"),
        "the last photo stays"
    );

    w.choose("contact-sheet");
    assert!(
        w.shows("cell-1") && !w.shows("cell-2"),
        "only they're on it"
    );
}

#[test]
fn photos_and_folders_dropped_together_are_browsed_as_one() {
    let (loose, trip) = (Scratch::new("drop-loose"), Scratch::new("drop-mixed"));
    let x = loose.photo("x.png", 8, 8);
    let notes = loose.file("notes.txt", b"not a photo");
    let b = trip.photo("b.png", 8, 8);
    trip.photo("a.png", 8, 8);
    let mut w = Window::open(None);

    w.drop_all(vec![x, notes, trip.0.clone(), b]);
    assert_eq!(w.showing().as_deref(), Some("x.png"));
    assert_eq!(
        w.place(),
        Some((1, 3)),
        "the folder's photos in its place, each once, and no notes"
    );
    w.press(Key::Right);
    assert_eq!(w.showing().as_deref(), Some("a.png"));
}

#[test]
fn a_folder_with_no_photos_says_so_and_leaves_the_photo_open() {
    let (open, empty) = (Scratch::new("drop-open"), Scratch::new("drop-empty"));
    let mut w = Window::open(Some(open.photo("kept.png", 8, 8)));
    empty.file("notes.txt", b"not a photo");

    w.drop_all(vec![empty.0.clone()]);
    assert_eq!(w.showing().as_deref(), Some("kept.png"));
    assert_eq!(w.place(), Some((1, 1)), "among its own still");
    let notice = w.notice().expect("a notice");
    assert!(
        notice.starts_with("There are no photos in “picha-drop-empty"),
        "{notice}"
    );
}

#[test]
fn a_photo_dropped_after_a_group_steps_through_its_folder_again() {
    let dir = Scratch::new("drop-back");
    for name in ["a.png", "b.png", "c.png"] {
        dir.photo(name, 8, 8);
    }
    let mut w = Window::open(None);
    w.drop_all(vec![dir.0.join("a.png"), dir.0.join("c.png")]);
    assert_eq!(w.place(), Some((1, 2)));

    w.drop_on(dir.0.join("b.png"));
    assert_eq!(w.place(), Some((2, 3)));
}
