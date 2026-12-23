//! The stage: the part of the window the photo is drawn on, or the place to open one, and in a
//! slideshow the whole window.
//!
//! Each photo shown gets a frame of its own, filling the stage, so stepping to another never
//! morphs one photo into the next. Stepped to, the new photo slides in from the side it comes
//! from as the one before slides out the other side, the two side by side; opened anew, it's
//! simply there.

use rune::tok::{self, type_};
use rune::{
    Color, Cursor, Drag, Edge, El, Image, SpringPair, SurfaceFit, TextStyle, Transition, Tx, col,
    el, text,
};

use crate::app::{self, App, Arrival, Decode};
use crate::i18n::t;

/// Where the photo is drawn, `size` points: zoomed and moved about by a pinch, scrolling and
/// dragging, as the View menu and the dock zoom it.
pub(super) fn stage(app: &App, t: &tok::Theme, dark: bool, size: [f32; 2]) -> El {
    let shown = match (app.current(), app.decode()) {
        (Some(path), Some(decode)) => match decode {
            // Nothing to draw until macOS has read it; that takes a moment.
            Decode::Converting => el().w_full().h_full(),
            Decode::Image(image) => match image.error() {
                Some(why) => failed(t, &app::title(path), &why.to_string()),
                None => photo(app, image, &app::title(path), size),
            },
            Decode::Failed(why) => failed(t, &app::title(path), &why.to_string()),
        },
        _ => empty(t, dark),
    };
    let slide = Slide::of(app.arrival().0);
    let stage = el()
        .key("stage")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .clip_rounded(0.0)
        // The stage comes up with the photo on it, as when the contact sheet gives way to it:
        // only a step slides one in.
        .mount_whole()
        .child_exit(slide.exit)
        .on_magnify(|s: &mut App, e, tx| s.pinch(e, tx))
        .on_wheel(|s: &mut App, e, tx| s.scroll(e, tx))
        .on_smart_magnify(|s: &mut App, x, y, tx| s.smart_magnify(x, y, tx))
        .child(slide.frame(app, shown));
    // A photo larger than the stage can be dragged to show more of it.
    let movable = app
        .photo_size()
        .is_some_and(|photo| app.zoom().overflows(size, photo));
    if !movable {
        return stage;
    }
    stage
        .cursor(if app.grabbing() {
            Cursor::Grabbing
        } else {
            Cursor::Grab
        })
        .on_drag(|s: &mut App, d: &mut Drag, tx: &mut Tx| s.drag(d, tx))
}

/// A slideshow: the photo alone, fitted, on black, without the pointer.
pub(super) fn slideshow(app: &App) -> El {
    let photo = match app.decode() {
        Some(Decode::Image(image)) if image.error().is_none() => el()
            .key("photo")
            .w_full()
            .h_full()
            .pixels_fit(image.pixels(), SurfaceFit::Fit),
        _ => el(),
    };
    let slide = Slide::of(app.arrival().0);
    el().key("slideshow")
        .w_full()
        .h_full()
        .fill(Color::BLACK)
        .cursor(Cursor::Hidden)
        .clip_rounded(0.0)
        .mount_whole()
        .child_exit(slide.exit)
        .child(slide.frame(app, photo))
}

/// How the photo on screen comes on, and how the one before it goes.
struct Slide {
    /// How it comes on, if it moves at all.
    enter: Option<Transition>,
    exit: Transition,
}

impl Slide {
    /// For a photo that came `arrival`. Stepped to, it slides in from the side it comes from as
    /// the one before slides out the other side, the two side by side. Opened anew, it's simply
    /// there in the other's place.
    fn of(arrival: Arrival) -> Slide {
        let (from, to) = match arrival {
            Arrival::InPlace => {
                return Slide {
                    enter: None,
                    exit: Transition::none(),
                };
            }
            Arrival::Next => (Edge::Trailing, Edge::Leading),
            Arrival::Previous => (Edge::Leading, Edge::Trailing),
        };
        // One spring for both, so they travel as one strip.
        let glide = SpringPair::new(tok::motion::GLIDE, tok::motion::GLIDE);
        Slide {
            enter: Some(Transition::move_edge(from).springs(glide)),
            // Opaque until it's out of sight: a slide, not a fade.
            exit: Transition::move_edge(to).fade_last(0.01).springs(glide),
        }
    }

    /// The photo on screen, or what's there in its place, in a frame filling the stage: a frame
    /// of its own for each photo shown, so none morphs out of the one before.
    fn frame(&self, app: &App, content: El) -> El {
        let (_, shown) = app.arrival();
        let frame = el()
            .key(format!("shown-{shown}"))
            .w_full()
            .h_full()
            .child(content);
        match self.enter {
            // What's in it rides in with it.
            Some(enter) => frame.transition(enter),
            // Nothing in it fades in either.
            None => frame.mount_whole(),
        }
    }
}

/// The photo, where its zoom puts it on a stage of `stage` points.
fn photo(app: &App, image: &Image, name: &str, stage: [f32; 2]) -> El {
    let photo = el().key("photo").role("img").label(name);
    let Some(size) = app.photo_size() else {
        return photo
            .w_full()
            .h_full()
            .pixels_fit(image.pixels(), SurfaceFit::Fit);
    };
    let [x, y, w, h] = app.zoom().rect(stage, size);
    photo.absolute(x, y).size(w, h).pixels(image.pixels())
}

fn empty(t: &tok::Theme, dark: bool) -> El {
    let open = el()
        .key("open")
        .role("button")
        .label(t!("empty.open"))
        .focusable(true)
        .px(14.0)
        .py(7.0)
        .radius(8.0)
        .fill(tok::accent(0, dark))
        .on_press(|s: &mut App, tx: &mut Tx| s.pick(tx))
        .child(
            text(t!("empty.open"))
                .font(type_::TITLE)
                .color(Color::WHITE),
        );
    col()
        .key("empty")
        .w_full()
        .h_full()
        .center()
        .gap(12.0)
        .child(
            text(t!("empty.title"))
                .font(TextStyle::new(20.0, 600.0))
                .color(t.text),
        )
        .child(
            text(t!("empty.hint"))
                .font(type_::BODY)
                .color(t.text_secondary),
        )
        .child(open)
}

fn failed(t: &tok::Theme, name: &str, why: &str) -> El {
    col()
        .key("failed")
        .w_full()
        .h_full()
        .center()
        .gap(8.0)
        .padding(24.0)
        .child(
            text(t!("failed.title", name = name))
                .font(TextStyle::new(17.0, 600.0))
                .color(t.text),
        )
        .child(text(why).font(type_::BODY).color(t.text_secondary))
}
