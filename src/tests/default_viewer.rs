//! Being the app photos open in: Picha asks the once, from Applications, and the app menu offers
//! it from then on.

use super::Window;
use crate::platform::appkit::{DEFAULT_VIEWER, DefaultViewer, Viewer};

/// Photos open in `viewer` for this test, and asking whether they should open in Picha gets
/// `answer`.
fn photos_open_in(viewer: Viewer, answer: bool) {
    DEFAULT_VIEWER.with(|d| {
        *d.borrow_mut() = DefaultViewer {
            viewer,
            answer,
            ..DefaultViewer::default()
        };
    });
}

/// How many times Picha has asked.
fn asked() -> usize {
    DEFAULT_VIEWER.with(|d| d.borrow().asked)
}

impl Window {
    /// What Picha does once the window is up: ask, maybe, whether photos should open in it.
    fn offer(&mut self) {
        self.rt.update(|s, tx| s.offer_default(tx));
        self.settle();
    }
}

#[test]
fn picha_asks_once_whether_photos_should_open_in_it() {
    photos_open_in(Viewer::Another, true);
    let mut w = Window::open(None);
    assert!(w.enabled("make-default"));

    w.offer();
    assert_eq!(asked(), 1);
    assert_eq!(w.rt.state.viewer(), Viewer::Picha);
    assert_eq!(w.notice().as_deref(), Some("Photos now open in Picha."));
    assert!(!w.enabled("make-default"), "dimmed once they do");

    // Changed back in Finder, then Picha opened again: it doesn't ask again.
    DEFAULT_VIEWER.with(|d| d.borrow_mut().viewer = Viewer::Another);
    let mut again = Window::open(None);
    again.offer();
    assert_eq!(asked(), 1, "asked only the once");
    assert!(again.enabled("make-default"));
}

#[test]
fn after_a_no_the_app_menu_offers_it() {
    photos_open_in(Viewer::Another, false);
    let mut w = Window::open(None);
    w.offer();
    assert_eq!(asked(), 1);
    assert_eq!(w.rt.state.viewer(), Viewer::Another);
    assert_eq!(w.notice(), None);
    w.offer();
    assert_eq!(asked(), 1, "never asked again");

    w.choose("make-default");
    assert_eq!(asked(), 1, "the menu item doesn't ask, it does it");
    assert_eq!(w.rt.state.viewer(), Viewer::Picha);
    assert_eq!(w.notice().as_deref(), Some("Photos now open in Picha."));
    assert!(!w.enabled("make-default"));
}

#[test]
fn picha_already_the_app_photos_open_in_doesnt_ask() {
    photos_open_in(Viewer::Picha, true);
    let mut w = Window::open(None);
    w.offer();
    assert_eq!(asked(), 0);
    assert!(!w.enabled("make-default"));
}

#[test]
fn outside_applications_picha_doesnt_ask_and_says_to_move_it_there() {
    photos_open_in(Viewer::Uninstalled, true);
    let mut w = Window::open(None);
    w.offer();
    assert_eq!(asked(), 0);

    w.choose("make-default");
    assert_eq!(w.rt.state.viewer(), Viewer::Uninstalled);
    assert_eq!(
        w.notice().as_deref(),
        Some("Move Picha to the Applications folder first, so photos can open in it.")
    );
}

#[test]
fn a_change_made_in_finder_shows_as_the_window_comes_to_the_front() {
    photos_open_in(Viewer::Picha, true);
    let mut w = Window::open(None);
    assert!(!w.enabled("make-default"));

    DEFAULT_VIEWER.with(|d| d.borrow_mut().viewer = Viewer::Another);
    w.rt.update(|s, tx| s.focused(true, tx));
    assert!(w.enabled("make-default"));
}
