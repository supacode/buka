//! The folder's photos as thumbnails: down the window's left side, or as a contact sheet in the
//! photo's place. Picking one shows it.

use rune::tok;
use rune::{Color, El, GrowthSpec, ScrollSpec, SurfaceFit, TextStyle, Tx, col, el, text};

use crate::app::{self, App};
use crate::library::thumbs::Thumb;

/// The sidebar's width, a row's height in it, and the box a thumbnail fits in there.
pub(crate) const SIDEBAR_W: f32 = 168.0;
const ROW_H: f32 = 126.0;
const SIDE_BOX: [f32; 2] = [124.0, 92.0];

/// A contact sheet cell's size, and the box its thumbnail fits in.
const CELL: (f32, f32) = (176.0, 168.0);
const SHEET_BOX: [f32; 2] = [160.0, 128.0];

/// The key of the sidebar's row for the photo at `i` in the folder.
pub fn thumb_key(i: usize) -> String {
    format!("thumb-{i}")
}

/// The key of the contact sheet's cell for the photo at `i` in the folder.
pub fn cell_key(i: usize) -> String {
    format!("cell-{i}")
}

/// The folder's photos down the window's left side, the one on screen marked.
pub(super) fn sidebar(app: &App, dark: bool) -> El {
    let version = (app.thumbs_version(), app.position(), dark);
    col()
        .key("sidebar")
        .w(SIDEBAR_W)
        .h_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .key("thumbs")
                .w_full()
                .py(6.0)
                .growth(GrowthSpec::default())
                .virtual_rows(
                    app.photos().len(),
                    ROW_H,
                    |_: &App, i| thumb_key(i).into(),
                    move |s: &App, i| thumb(s, i, dark, false),
                )
                .virtual_rows_version(version),
        )
}

/// The folder's photos in a grid, in the photo's place: picking one shows it.
pub(super) fn contact_sheet(app: &App, dark: bool) -> El {
    let version = (app.thumbs_version(), app.position(), dark);
    col()
        .key("sheet")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .key("cells")
                .w_full()
                .padding(16.0)
                .gap(8.0)
                .growth(GrowthSpec::default())
                .virtual_grid(
                    app.photos().len(),
                    CELL,
                    |_: &App, i| cell_key(i).into(),
                    move |s: &App, i| thumb(s, i, dark, true),
                )
                .virtual_rows_version(version),
        )
}

/// The photo at `i` in the folder as a thumbnail over its name, in the sidebar or on the
/// contact sheet: marked if it's the one on screen, and showing it when clicked.
fn thumb(app: &App, i: usize, dark: bool, sheet: bool) -> El {
    let t = tok::theme(dark);
    let Some(path) = app.photos().get(i) else {
        return el();
    };
    let name = app::title(path);
    let on_screen = app.position().is_some_and(|(at, _)| at == i);
    let accent = tok::accent(0, dark);
    let picture = match app.thumb(path) {
        Some(Thumb::Made(image)) if image.error().is_none() => el()
            .w_full()
            .h_full()
            .pixels_fit(image.pixels(), SurfaceFit::Fit),
        // Making it, or it couldn't be made.
        _ => el().w_full().h_full().radius(3.0).fill(t.hover),
    };
    let [w, h] = if sheet { SHEET_BOX } else { SIDE_BOX };
    let mut frame = el().size(w, h).padding(4.0).radius(6.0).child(picture);
    let mut label = el().max_w(w).px(6.0).py(1.0).radius(4.0).child(
        text(name.clone())
            .font(TextStyle::new(11.0, 500.0))
            .color(if on_screen { Color::WHITE } else { t.text })
            .max_w(w - 12.0)
            .truncate_middle(),
    );
    if on_screen {
        frame = frame.fill(t.hover).border(2.0, accent);
        label = label.fill(accent);
    }
    let (cell_w, cell_h) = if sheet { CELL } else { (SIDEBAR_W, ROW_H) };
    col()
        .size(cell_w, cell_h)
        .items_center()
        .justify_center()
        .gap(5.0)
        .role("button")
        .label(name)
        .on_press(move |s: &mut App, tx: &mut Tx| {
            if sheet {
                s.pick_from_sheet(i, tx);
            } else {
                s.go_to(i, tx);
            }
        })
        .child(frame)
        .child(label)
}
