//! The window: the photo, fitted inside it or zoomed, with a dock along the bottom for stepping
//! through its folder and zooming, or a place to open one (`stage`, `dock`). Beside the photo,
//! the folder's thumbnails; in its place, the contact sheet (`browser`); or, in a slideshow, only
//! the photo.

mod browser;
mod dock;
mod glyphs;
mod stage;

use rune::tok;
use rune::{Color, Cx, El, el, row};

pub(crate) use browser::SIDEBAR_W;
pub use browser::{cell_key, thumb_key};

use crate::app::{App, Sidebar};
use crate::library;

pub fn view(app: &App, cx: &mut Cx<App>) -> El {
    app.saw_full_screen(cx.is_full_screen());
    let (w, h) = cx.window_size();
    if app.in_slideshow() {
        app.saw_stage([w, h]);
        return stage::slideshow(app);
    }
    let dark = cx.system_dark();
    let t = tok::theme(dark);
    let listed = app.position().is_some();
    let thumbnails = listed && app.sidebar() == Sidebar::Thumbnails;
    let sheet = listed && app.sidebar() == Sidebar::ContactSheet;
    // Where the photo's part of the window starts, past the sidebar and the line beside it.
    let left = if thumbnails {
        browser::SIDEBAR_W + 1.0
    } else {
        0.0
    };
    let mut window = row()
        .key("window")
        .w_full()
        .h_full()
        .fill(t.bg)
        // A photo, a folder, or photos and folders together.
        .accepts_files(library::opens)
        .on_drop_files(|s: &mut App, files, tx| {
            s.dropping = false;
            s.open_files(files, tx);
        })
        .on_drop_hover(|s: &mut App, over, _| s.dropping = over);
    if thumbnails {
        window = window
            .child(browser::sidebar(app, dark))
            .child(el().w(1.0).h_full().fill(t.separator));
    }
    window = if sheet {
        window.child(browser::contact_sheet(app, dark))
    } else {
        app.saw_stage([w - left, h]);
        window.child(stage::stage(app, &t, dark, [w - left, h]))
    };
    if let Some(dock) = dock::dock(app, &t, dark, left) {
        window = window.child(dock);
    }
    if let Some(news) = app.notice() {
        window = window.child(dock::notice(news, &t, dark, app.dock_visible(), left));
    }
    if app.dropping {
        window = window.child(
            el().key("drop-ring")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .border(3.0, tok::accent(0, dark)),
        );
    }
    window
}

/// The frosted glass the dock and notices are made of.
fn glass(dark: bool) -> Color {
    if dark {
        Color::BLACK.alpha(0.42)
    } else {
        Color::WHITE.alpha(0.62)
    }
}
