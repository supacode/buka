//! The stage: the part of the window the photo is drawn on, or the place to open one, and in a
//! slideshow the whole window.
//!
//! Each photo shown gets a frame of its own, filling the stage, so the next is simply there in
//! place of the one before: it never slides, fades or morphs out of it.

use rune::tok::{self, type_};
use rune::{Color, Cursor, Drag, El, Pixels, SurfaceFit, TextStyle, Transition, Tx, col, el, text};

use crate::app::{self, App, Decode};
use crate::i18n::t;

/// Where the photo is drawn, `size` points: zoomed and moved about by a pinch, scrolling and
/// dragging, as the View menu and the dock zoom it.
pub(super) fn stage(app: &App, t: &tok::Theme, dark: bool, size: [f32; 2]) -> El {
    let shown = match (app.current(), app.decode()) {
        (Some(path), Some(decode)) => match decode {
            // Nothing to draw until macOS has decoded it; that takes a moment.
            Decode::Decoding => el().w_full().h_full(),
            Decode::Photo(shown) => photo(app, &shown.pixels, &app::title(path), size),
            Decode::Image(image) => match image.error() {
                Some(why) => failed(t, &app::title(path), &why.to_string()),
                None => photo(app, image.pixels(), &app::title(path), size),
            },
            Decode::Failed(why) => failed(t, &app::title(path), &why.to_string()),
        },
        _ => empty(t, dark),
    };
    let stage = el()
        .key("stage")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .clip_rounded(0.0)
        // The stage comes up with the photo on it, as when the contact sheet gives way to it,
        // and the photo before goes at once.
        .mount_whole()
        .child_exit(Transition::none())
        .on_magnify(|s: &mut App, e, tx| s.pinch(e, tx))
        .on_wheel(|s: &mut App, e, tx| s.scroll(e, tx))
        .on_smart_magnify(|s: &mut App, x, y, tx| s.smart_magnify(x, y, tx))
        .child(frame(app, shown));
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
    let pixels = match app.decode() {
        Some(Decode::Photo(shown)) => Some(&shown.pixels),
        Some(Decode::Image(image)) if image.error().is_none() => Some(image.pixels()),
        _ => None,
    };
    let photo = match pixels {
        Some(pixels) => el()
            .key("photo")
            .w_full()
            .h_full()
            .pixels_fit(pixels, SurfaceFit::Fit),
        None => el(),
    };
    el().key("slideshow")
        .w_full()
        .h_full()
        .fill(Color::BLACK)
        .cursor(Cursor::Hidden)
        .clip_rounded(0.0)
        .mount_whole()
        .child_exit(Transition::none())
        .child(frame(app, photo))
}

/// The photo on screen, or what's there in its place, in a frame filling the stage: a frame of
/// its own for each photo shown, there whole at once, so none morphs out of the one before.
fn frame(app: &App, content: El) -> El {
    el().key(format!("shown-{}", app.shown()))
        .w_full()
        .h_full()
        .mount_whole()
        .child(content)
}

/// The photo, where its zoom puts it on a stage of `stage` points: at its own size, however
/// many of its pixels were decoded.
fn photo(app: &App, pixels: &Pixels, name: &str, stage: [f32; 2]) -> El {
    let photo = el().key("photo").role("img").label(name);
    let Some(size) = app.photo_size() else {
        return photo.w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit);
    };
    let [x, y, w, h] = app.zoom().rect(stage, size);
    photo.absolute(x, y).size(w, h).pixels(pixels)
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
