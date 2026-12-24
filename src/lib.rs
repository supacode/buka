//! Picha: a small, quick photo viewer for macOS.
//!
//! - `app`: what the window holds and does, the photo on screen among the others in its folder;
//! - `ui`: how it's drawn;
//! - `menu`: the File and View menus, and the app menu's own item;
//! - `i18n`: every word, from the catalogs in `locales/` and macOS's own;
//! - `library`: the photos on disk, and their thumbnails;
//! - `zoom`: where the photo is drawn, and how big;
//! - `platform`: what's asked of macOS itself, where Rune doesn't offer it.

// Only `platform::appkit` and `platform::imageio`, which call macOS's own APIs, may opt out.
#![deny(unsafe_code)]

mod app;
mod error;
mod i18n;
mod library;
mod menu;
mod platform;
#[cfg(test)]
mod tests;
mod ui;
mod zoom;

use std::path::PathBuf;
use std::time::Duration;

use app::App;
use rune::AppSpec;

/// The app's name, which macOS never translates.
pub const NAME: &str = "Picha";

/// How long a headless `--snap --settle` run waits for the photo to decode before capturing.
const SETTLE: Duration = Duration::from_secs(10);

/// The window's size when it opens, and the least it can be made.
const SIZE: (f32, f32) = (960.0, 680.0);
const MIN_SIZE: (f32, f32) = (360.0, 260.0);

/// The app, opening on `first` if a photo was named.
fn build(first: Option<PathBuf>) -> rune::App<App> {
    let title = first
        .as_deref()
        .map_or_else(|| NAME.to_string(), app::title);
    let spec = AppSpec {
        min_size: Some(MIN_SIZE),
        setup: Some(App::setup),
        poll: Some(App::poll),
        on_key: Some(App::key),
        ..AppSpec::without_init(title, SIZE, ui::view)
    };
    // The menus as they are before the window is up; the app sets them again as photos open.
    let shape = menu::Shape {
        photo: first.is_some(),
        recent: platform::appkit::recent(),
        openers: first
            .as_deref()
            .map(platform::appkit::openers)
            .unwrap_or_default(),
        fitted: true,
        dock: true,
        ..menu::Shape::default()
    };
    let (items, _) = menu::items(&shape);
    let app = spec
        .with_init(move || App::new(first))
        .on_open_files(App::open_files)
        .on_focus(App::focused)
        .settle_ready(SETTLE, App::settled);
    items.into_iter().fold(app, rune::App::menu_item)
}

/// Opens the window, showing the photo named on the command line if there is one.
pub fn start() {
    // Made absolute so its folder can be listed whatever the working directory.
    let first = rune::extra_args()
        .first()
        .map(|arg| std::path::absolute(arg).unwrap_or_else(|_| PathBuf::from(arg)));
    // The menu bar reads in the language macOS runs Picha in, Rune's own items too.
    i18n::init();
    platform::show_icon();
    platform::appkit::leave_out_emoji_palette();
    let app = build(first);
    let handle = app.handle();
    app.on_ready(move |window| {
        let menu = handle.clone();
        let window = window.clone();
        handle.update(move |s, tx| {
            s.attach_menu(menu);
            s.attach_window(window);
            s.offer_default(tx);
        });
    })
    .run();
}
