//! The File and View menus, laid out like Preview's, in macOS's words and with its symbols; and
//! the one item Picha adds to the app menu, to have photos open in it.
//!
//! Picha only views photos: everything else on the File menu hands the photo to macOS, or to
//! the app of macOS's that does the job (Finder, the apps that open photos, Image Capture,
//! Screenshot, the share sheet, Preview's printing, `sips`). The View menu is Preview's for a
//! photo: the sidebar of thumbnails or the contact sheet, zoom, the dock (Picha's toolbar),
//! the slideshow and full screen; and Float on Top.

use std::path::PathBuf;

use rune::{MenuItem, Shortcut, Tx};
use rune_i18n::Key;

use crate::app::{self, App, Sidebar};
use crate::i18n::{self, key, t};
use crate::platform::appkit::{Icon, Opener, Viewer};
use crate::platform::apps::{IMAGE_CAPTURE, SCREENSHOT};

/// What the menus depend on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// Which app photos open in.
    pub viewer: Viewer,
    /// Whether a photo is open.
    pub photo: bool,
    /// The files macOS lists as recently opened, newest first.
    pub recent: Vec<PathBuf>,
    /// The apps that can open the photo, the default first.
    pub openers: Vec<Opener>,
    pub sidebar: Sidebar,
    /// Whether there's a photo on screen to zoom.
    pub zoomable: bool,
    /// Whether the photo is fitted to the window.
    pub fitted: bool,
    /// Whether the dock shows.
    pub dock: bool,
    pub slideshow: bool,
    pub full_screen: bool,
    /// Whether the window floats on top of other apps' windows.
    pub on_top: bool,
}

/// The menu bar's custom items, and the icon beside each, by its title.
pub fn items(shape: &Shape) -> (Vec<MenuItem<App>>, Vec<(String, Icon)>) {
    let mut menu = Menu::default();
    menu.make_default(shape.viewer);
    file(menu.named("File"), shape);
    view(menu.named("View"), shape);
    (menu.items, menu.icons)
}

fn file(menu: &mut Menu, shape: &Shape) {
    let photo = shape.photo;
    menu.add(
        Item::new(key!("menu.open"), "open", App::pick)
            .keys("cmd+o")
            .symbol("folder"),
    );
    menu.open_recent(&shape.recent);
    menu.open_with(photo, &shape.openers);
    menu.separator();
    menu.add(
        Item::new(key!("menu.show_in_finder"), "finder", App::show_in_finder)
            .enabled(photo)
            .symbol("finder"),
    );
    menu.add(
        Item::new(key!("menu.move_to_trash"), "trash", App::trash)
            .keys("cmd+backspace")
            .enabled(photo)
            .symbol("trash"),
    );
    menu.separator();
    menu.add(
        Item::new(key!("menu.import_from_camera"), "import-camera", |s, tx| {
            s.launch(IMAGE_CAPTURE, tx)
        })
        .symbol("camera"),
    );
    menu.add(
        Item::new(
            key!("menu.import_from_scanner"),
            "import-scanner",
            |s, tx| s.launch(IMAGE_CAPTURE, tx),
        )
        .symbol("scanner"),
    );
    menu.add(
        Item::new(key!("menu.take_screenshot"), "screenshot", |s, tx| {
            s.launch(SCREENSHOT, tx)
        })
        .symbol("camera.viewfinder"),
    );
    menu.separator();
    menu.add(
        Item::new(key!("menu.export"), "export", |s, tx| s.export(false, tx))
            .enabled(photo)
            .symbol("square.and.arrow.up.on.square"),
    );
    menu.add(
        Item::new(key!("menu.export_as_pdf"), "export-pdf", |s, tx| {
            s.export(true, tx)
        })
        .enabled(photo)
        .symbol("doc.richtext"),
    );
    menu.add(
        Item::new(key!("menu.share"), "share", App::share)
            .enabled(photo)
            .symbol("square.and.arrow.up"),
    );
    menu.separator();
    menu.add(
        Item::new(key!("menu.print"), "print", App::print)
            .keys("cmd+p")
            .enabled(photo)
            .symbol("printer"),
    );
}

fn view(menu: &mut Menu, shape: &Shape) {
    let sidebar = shape.sidebar;
    menu.add(
        Item::new(key!("menu.hide_sidebar"), "sidebar-hide", |s, tx| {
            s.set_sidebar(Sidebar::Hidden, tx)
        })
        .keys("alt+cmd+1")
        .checked(sidebar == Sidebar::Hidden)
        .symbol("sidebar.left"),
    );
    menu.add(
        Item::new(key!("menu.thumbnails"), "sidebar-thumbnails", |s, tx| {
            s.set_sidebar(Sidebar::Thumbnails, tx)
        })
        .keys("alt+cmd+2")
        .checked(sidebar == Sidebar::Thumbnails)
        .symbol("sidebar.squares.left"),
    );
    menu.add(
        Item::new(key!("menu.contact_sheet"), "contact-sheet", |s, tx| {
            s.set_sidebar(Sidebar::ContactSheet, tx)
        })
        .keys("alt+cmd+6")
        .checked(sidebar == Sidebar::ContactSheet)
        .symbol("square.grid.3x3"),
    );
    menu.separator();
    let zoomable = shape.zoomable;
    menu.add(
        Item::new(key!("menu.actual_size"), "actual-size", App::actual_size)
            .keys("cmd+0")
            .enabled(zoomable)
            .symbol("1.magnifyingglass"),
    );
    menu.add(
        Item::new(key!("menu.zoom_to_fit"), "zoom-to-fit", App::zoom_to_fit)
            .keys("cmd+9")
            .enabled(zoomable)
            .checked(zoomable && shape.fitted)
            .symbol("arrow.up.left.and.down.right.magnifyingglass"),
    );
    menu.add(
        Item::new(key!("menu.zoom_in"), "zoom-in", App::zoom_in)
            .keys("cmd+plus")
            .enabled(zoomable)
            .symbol("plus.magnifyingglass"),
    );
    menu.add(
        Item::new(key!("menu.zoom_out"), "zoom-out", App::zoom_out)
            .keys("cmd+minus")
            .enabled(zoomable)
            .symbol("minus.magnifyingglass"),
    );
    menu.separator();
    // Preview's Hide Toolbar has no symbol.
    let toolbar = if shape.dock {
        key!("menu.hide_toolbar")
    } else {
        key!("menu.show_toolbar")
    };
    menu.add(Item::new(toolbar, "toolbar", App::toggle_dock).keys("alt+cmd+t"));
    menu.separator();
    menu.add(
        Item::new(key!("menu.slideshow"), "slideshow", App::slideshow)
            .keys("shift+cmd+f")
            .enabled(shape.photo)
            .symbol("play.rectangle"),
    );
    let (full_screen, symbol) = if shape.full_screen {
        (
            key!("menu.exit_full_screen"),
            "arrow.down.right.and.arrow.up.left",
        )
    } else {
        (
            key!("menu.enter_full_screen"),
            "arrow.up.left.and.arrow.down.right",
        )
    };
    menu.add(
        Item::new(full_screen, "full-screen", App::toggle_full_screen)
            .keys("ctrl+cmd+f")
            .symbol(symbol),
    );
    menu.separator();
    menu.add(
        Item::new(
            key!("menu.float_on_top"),
            "float-on-top",
            App::toggle_on_top,
        )
        .checked(shape.on_top)
        .symbol("pin"),
    );
}

/// One of the menus' items: its word, its id, and what it does.
struct Item {
    word: Key,
    id: &'static str,
    action: fn(&mut App, &mut Tx),
    keys: Option<&'static str>,
    enabled: bool,
    checked: Option<bool>,
    /// The SF Symbol beside it, if it has one.
    symbol: Option<&'static str>,
}

impl Item {
    fn new(word: Key, id: &'static str, action: fn(&mut App, &mut Tx)) -> Self {
        Self {
            word,
            id,
            action,
            keys: None,
            enabled: true,
            checked: None,
            symbol: None,
        }
    }

    /// Its key equivalent, as Rune writes them: `cmd+o`.
    fn keys(self, keys: &'static str) -> Self {
        Self {
            keys: Some(keys),
            ..self
        }
    }

    fn enabled(self, enabled: bool) -> Self {
        Self { enabled, ..self }
    }

    /// Ticked, or not: one of a set to pick from, or a setting.
    fn checked(self, on: bool) -> Self {
        Self {
            checked: Some(on),
            ..self
        }
    }

    fn symbol(self, symbol: &'static str) -> Self {
        Self {
            symbol: Some(symbol),
            ..self
        }
    }
}

/// The menu bar's items as they're added, and the icons beside them.
#[derive(Default)]
struct Menu {
    /// The menu items are added to.
    name: &'static str,
    items: Vec<MenuItem<App>>,
    icons: Vec<(String, Icon)>,
}

impl Menu {
    /// Adds what follows to the menu called `name`.
    fn named(&mut self, name: &'static str) -> &mut Self {
        self.name = name;
        self
    }

    fn add(&mut self, item: Item) {
        let title = i18n::text(item.word);
        let mut built = MenuItem::new(title, item.action)
            .id(item.id)
            .menu(self.name)
            .enabled(item.enabled);
        if let Some(Ok(keys)) = item.keys.map(str::parse::<Shortcut>) {
            built = built.key_equivalent(keys);
        }
        if let Some(on) = item.checked {
            built = built.checked(on);
        }
        self.push(built, item.word, item.symbol);
    }

    /// Adds `item`, with the SF Symbol `symbol` beside it if there is one.
    fn push(&mut self, item: MenuItem<App>, word: Key, symbol: Option<&'static str>) {
        if let Some(symbol) = symbol {
            self.icons
                .push((i18n::text(word).to_string(), Icon::Symbol(symbol)));
        }
        self.items.push(item);
    }

    fn separator(&mut self) {
        self.items.push(MenuItem::separator().menu(self.name));
    }

    /// The app menu's own item, set apart after About: making Picha the app photos open in.
    /// It's dimmed once they do. Until Picha is in Applications, it says to move it there.
    fn make_default(&mut self, viewer: Viewer) {
        /// About, by its action, which is how Rune finds an item of AppKit's to put others after.
        const ABOUT: &str = "orderFrontStandardAboutPanel:";
        let title = t!("menu.make_default", app = crate::NAME);
        self.icons
            .push((title.clone(), Icon::Symbol("photo.badge.checkmark")));
        // Each put after About follows the one before it.
        self.items.push(MenuItem::separator().after(ABOUT));
        self.items.push(
            MenuItem::new(title, App::make_default)
                .id("make-default")
                .after(ABOUT)
                .enabled(viewer != Viewer::Picha),
        );
    }

    /// Open Recent: the files, newest first, each with its icon, and Clear Menu.
    fn open_recent(&mut self, recent: &[PathBuf]) {
        let mut items: Vec<MenuItem<App>> = Vec::new();
        for (i, path) in recent.iter().enumerate() {
            let title = app::title(path);
            self.icons.push((title.clone(), Icon::File(path.clone())));
            let path = path.clone();
            items.push(
                MenuItem::with_action(title, move |s: &mut App, tx| s.open(path.clone(), tx))
                    .id(format!("recent-{i}")),
            );
        }
        if !items.is_empty() {
            items.push(MenuItem::separator());
        }
        items.push(
            MenuItem::new(i18n::text(key!("menu.clear_menu")), App::clear_recent)
                .id("recent-clear")
                .enabled(!recent.is_empty()),
        );
        let word = key!("menu.open_recent");
        let submenu = MenuItem::submenu(i18n::text(word), items)
            .id("recent")
            .menu(self.name);
        self.push(submenu, word, Some("clock"));
    }

    /// Open With: the apps that can open the photo, each with its icon, the default first and
    /// set apart, as Finder lists them. Without a photo, or an app for it, the item is dimmed.
    fn open_with(&mut self, photo: bool, openers: &[Opener]) {
        const SYMBOL: Option<&str> = Some("arrow.up.forward.app");
        let word = key!("menu.open_with");
        if !photo || openers.is_empty() {
            let dimmed = MenuItem::new(i18n::text(word), |_: &mut App, _: &mut Tx| {})
                .id("open-with")
                .menu(self.name)
                .enabled(false);
            self.push(dimmed, word, SYMBOL);
            return;
        }
        let mut items = Vec::new();
        for (i, opener) in openers.iter().enumerate() {
            self.icons
                .push((opener.name.clone(), Icon::File(opener.path.clone())));
            let app = opener.path.clone();
            items.push(
                MenuItem::with_action(opener.name.clone(), move |s: &mut App, tx| {
                    s.open_with(&app, tx)
                })
                .id(format!("open-with-{i}")),
            );
            if i == 0 && openers.len() > 1 {
                items.push(MenuItem::separator());
            }
        }
        let submenu = MenuItem::submenu(i18n::text(word), items)
            .id("open-with")
            .menu(self.name);
        self.push(submenu, word, SYMBOL);
    }
}
