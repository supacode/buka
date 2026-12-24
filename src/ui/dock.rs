//! The dock, a frosted bar floating over the bottom of the photo for stepping through its folder
//! and zooming, and the notices that float above it.

use rune::tok;
use rune::{Color, El, Icon, TextStyle, Tx, el, icon, row, text};

use super::{glass, glyphs};
use crate::app::App;
use crate::i18n::{self, key, t};
use crate::zoom::Zoom;

/// The dock's height, and how far it floats above the window's bottom edge.
const DOCK_H: f32 = 44.0;
const DOCK_GAP: f32 = 20.0;

/// The dock: back, where this photo is in its folder, and on, once the folder is listed; then
/// zoom out and in. View > Hide Toolbar hides it. It floats over the part of the window past
/// `left`.
pub(super) fn dock(app: &App, t: &tok::Theme, dark: bool, left: f32) -> Option<El> {
    if !app.dock_visible() {
        return None;
    }
    let position = app.position();
    let zoomable = app.zoomable();
    if position.is_none() && !zoomable {
        return None;
    }
    let mut bar = row()
        .key("dock")
        .h(DOCK_H)
        .px(6.0)
        .items_center()
        .radius(DOCK_H / 2.0)
        .backdrop_blur(20.0)
        .fill(glass(dark))
        .border(0.5, t.separator)
        .shadow(6.0, 24.0, Color::BLACK.alpha(0.22));
    if let Some((at, count)) = position {
        let counter = el().w(76.0).center().child(
            text(t!("dock.position", at = at + 1, count = count))
                .key("counter")
                .font(TextStyle::new(13.0, 500.0).features("'tnum' 1"))
                .color(t.text),
        );
        bar = bar
            .child(step(app, t, -1))
            .child(counter)
            .child(step(app, t, 1));
    }
    if zoomable {
        if position.is_some() {
            bar = bar.child(el().w(1.0).h(20.0).mx(6.0).fill(t.separator));
        }
        bar = bar.child(zoom_button(t, false)).child(zoom_button(t, true));
    }
    let docked = row()
        .pin(Some(left), None, Some(0.0), Some(DOCK_GAP))
        .justify_center()
        .items_center()
        .gap(BESIDE);
    if zoomable && app.zoom() != Zoom::Fit {
        // An empty circle the size of the reset button on the dock's other side, so the dock
        // stays where it was, under the pointer, as the button comes and goes.
        Some(
            docked
                .child(el().size(DOCK_H, DOCK_H))
                .child(bar)
                .child(reset_button(t, dark)),
        )
    } else {
        Some(docked.child(bar))
    }
}

/// How far the reset button floats from the dock.
const BESIDE: f32 = 10.0;

/// A round glass button of its own beside the dock while the photo is zoomed, which fits it to
/// the window again, as View > Zoom to Fit and ⌘9 do.
fn reset_button(t: &tok::Theme, dark: bool) -> El {
    let action = i18n::text(key!("menu.zoom_to_fit"));
    let button = round_button("zoom-reset", &glyphs::FIT, t)
        .label(action)
        .help(t!("dock.shortcut", action = action, keys = "⌘9"))
        .focusable(true)
        .hover(t.hover)
        .on_press(|s: &mut App, tx: &mut Tx| s.zoom_to_fit(tx));
    el().size(DOCK_H, DOCK_H)
        .radius(DOCK_H / 2.0)
        .center()
        .backdrop_blur(20.0)
        .fill(glass(dark))
        .border(0.5, t.separator)
        .shadow(6.0, 24.0, Color::BLACK.alpha(0.22))
        .child(button)
}

/// The dock's button for the photo `by` places along, dimmed when there isn't one.
fn step(app: &App, t: &tok::Theme, by: isize) -> El {
    let (key, label, glyph) = if by < 0 {
        ("previous", t!("dock.previous"), &glyphs::PREVIOUS)
    } else {
        ("next", t!("dock.next"), &glyphs::NEXT)
    };
    let there = app.neighbour(by).is_some();
    let button = round_button(key, glyph, t)
        .label(label)
        .disabled(!there)
        .opacity(if there { 1.0 } else { 0.3 });
    if there {
        button
            .focusable(true)
            .hover(t.hover)
            .on_press(move |s: &mut App, tx: &mut Tx| {
                s.step(by, tx);
            })
    } else {
        button
    }
}

/// The dock's Zoom In or Zoom Out, which do as View's do, and as ⌘+ and ⌘− do.
fn zoom_button(t: &tok::Theme, zoom_in: bool) -> El {
    let (key, word, glyph, keys, action): (_, _, _, _, fn(&mut App, &mut Tx)) = if zoom_in {
        (
            "zoom-in",
            key!("menu.zoom_in"),
            &glyphs::ZOOM_IN,
            "⌘+",
            App::zoom_in,
        )
    } else {
        (
            "zoom-out",
            key!("menu.zoom_out"),
            &glyphs::ZOOM_OUT,
            "⌘−",
            App::zoom_out,
        )
    };
    let action_name = i18n::text(word);
    round_button(key, glyph, t)
        .label(action_name)
        .help(t!("dock.shortcut", action = action_name, keys = keys))
        .focusable(true)
        .hover(t.hover)
        .on_press(move |s: &mut App, tx: &mut Tx| action(s, tx))
}

/// A round button on the dock, showing `glyph`.
fn round_button(key: &'static str, glyph: &'static Icon, t: &tok::Theme) -> El {
    el().key(key)
        .role("button")
        .size(32.0, 32.0)
        .radius(16.0)
        .center()
        .child(icon(glyph, 18.0).color(t.text))
}

/// A line about something handed to macOS, floating above the dock, or where the dock would be,
/// over the part of the window past `left`.
pub(super) fn notice(news: &str, t: &tok::Theme, dark: bool, docked: bool, left: f32) -> El {
    let above = if docked {
        DOCK_GAP + DOCK_H + 10.0
    } else {
        DOCK_GAP
    };
    let pill = el()
        .key("notice")
        .role("status")
        .label(news)
        .px(14.0)
        .py(7.0)
        .radius(14.0)
        .backdrop_blur(20.0)
        .fill(glass(dark))
        .border(0.5, t.separator)
        .shadow(4.0, 16.0, Color::BLACK.alpha(0.18))
        .child(text(news).font(TextStyle::new(13.0, 500.0)).color(t.text));
    row()
        .pin(Some(left), None, Some(0.0), Some(above))
        .justify_center()
        .child(pill)
}
