//! What the window holds and does: the photo on screen among the others browsed (`browse`),
//! the File menu's hand-offs to macOS (`file`), how the photo is shown (`view`), being the app
//! photos open in (`viewer`), and the work done off the UI thread (`work`).

mod browse;
mod file;
mod view;
mod viewer;
mod work;

use std::cell::Cell;
use std::path::{Path, PathBuf};

use rune::{AppHandle, ImageCache, Key, KeyEvent, Tx, Waker, WindowHandle};

pub use browse::Decode;
pub use view::{Sidebar, window_for};

use browse::{Browsed, Decodes, Listing};
use file::Openers;
use view::Slideshow;
use work::{Done, Work};

use crate::library::thumbs::Thumbs;
use crate::menu;
use crate::platform::appkit::{self, Viewer};
use crate::zoom::Zoom;

/// How long a notice stays up, in seconds.
const NOTICE_FOR: f64 = 4.0;

pub struct App {
    /// Work done off the UI thread, which hands back what it finishes.
    work: Work,
    /// Reads and decodes photos on Rune's worker threads. `setup` makes it, with the waker that
    /// redraws the window when a decode lands.
    cache: Option<ImageCache>,
    /// A photo asked for before the cache existed, on the command line.
    first: Option<PathBuf>,

    // The photo on screen, among those browsed (`browse`).
    current: Option<PathBuf>,
    /// Counts the photos shown, so each is drawn afresh.
    shown: u64,
    browsed: Option<Browsed>,
    /// Where `current` is in `browsed`.
    at: Option<usize>,
    listing: Option<Listing>,
    decodes: Decodes,
    /// Photos or folders are being dragged over the window.
    pub dropping: bool,

    // The File menu (`file`).
    /// What Open Recent lists, newest first.
    recent: Vec<PathBuf>,
    /// Exports `sips` is still writing.
    exporting: usize,
    openers: Openers,

    // How the photo is shown (`view`).
    /// What's beside the photo, or in its place, and what the contact sheet gives way to.
    sidebar: Sidebar,
    before_sheet: Sidebar,
    thumbs: Thumbs,
    zoom: Zoom,
    /// Where the photo was when a drag of it began.
    grab: Option<Zoom>,
    /// Whether the dock shows: View > Hide Toolbar hides it.
    dock: bool,
    slideshow: Option<Slideshow>,
    /// Whether the window is full screen, as the view last saw.
    full_screen: Cell<bool>,
    /// The stage's size in points, as the view last laid it out: what photos are decoded for.
    stage: Cell<[f32; 2]>,
    /// How many pixels the sharpest screen has to a point.
    backing: f32,
    /// Whether the window floats on top of other apps' windows: View > Float on Top.
    on_top: bool,
    /// The window, to float it on top; none in tests.
    window: Option<WindowHandle>,
    /// When the window closes, on the frame clock, once Escape has faded it out.
    closing_at: Option<f64>,
    /// Whether the photo on screen had decoded when the window was last brought up to date:
    /// then it can be zoomed, and the dock has its zoom buttons.
    ready: bool,

    // Being the app photos open in (`viewer`).
    /// Which app photos open in, as last seen.
    viewer: Viewer,
    /// Whether macOS is still answering whether they'll open in Picha.
    making_default: bool,

    notice: Option<Notice>,
    menu_bar: MenuBar,
}

/// A line of news at the bottom of the window, about something handed to macOS.
struct Notice {
    text: String,
    /// When it goes, on the frame clock.
    until: f64,
}

/// The menu bar, kept in step with the window once it's up.
#[derive(Default)]
struct MenuBar {
    handle: Option<AppHandle<App>>,
    /// What it was last set for.
    set_for: Option<menu::Shape>,
}

impl MenuBar {
    /// Sets the menu bar for `shape`, if it isn't already.
    fn sync(&mut self, shape: menu::Shape) {
        let Some(handle) = &self.handle else {
            return;
        };
        if self.set_for.as_ref() == Some(&shape) {
            return;
        }
        let (items, icons) = menu::items(&shape);
        match handle.set_menu(items) {
            Ok(()) => appkit::set_menu_icons(icons),
            Err(why) => eprintln!("Picha: the menu bar couldn’t be set: {why:?}"),
        }
        self.set_for = Some(shape);
    }
}

impl App {
    /// The app, opening on `first` if a photo was named, in a window `size` points.
    pub fn new(first: Option<PathBuf>, size: (f32, f32)) -> Self {
        Self {
            work: Work::new(),
            cache: None,
            first,
            current: None,
            shown: 0,
            browsed: None,
            at: None,
            listing: None,
            decodes: Decodes::default(),
            dropping: false,
            recent: appkit::recent(),
            exporting: 0,
            openers: Openers::default(),
            sidebar: Sidebar::Hidden,
            before_sheet: Sidebar::Hidden,
            thumbs: Thumbs::default(),
            zoom: Zoom::Fit,
            grab: None,
            dock: true,
            slideshow: None,
            full_screen: Cell::new(false),
            // The window's, until it's laid out.
            stage: Cell::new([size.0, size.1]),
            backing: appkit::backing_scale(),
            on_top: appkit::floats_on_top(),
            window: None,
            closing_at: None,
            ready: false,
            viewer: appkit::viewer(),
            making_default: false,
            notice: None,
            menu_bar: MenuBar::default(),
        }
    }

    pub fn setup(&mut self, waker: Waker) {
        self.cache = Some(ImageCache::new(waker.clone()));
        self.work.set_waker(waker);
        if let Some(path) = self.first.take() {
            self.remember(&path);
            self.list(&path);
            self.show(path);
        }
    }

    /// Lets the app keep the menu bar in step with the window, dimming what needs a photo when
    /// there's none.
    pub fn attach_menu(&mut self, handle: AppHandle<App>) {
        appkit::watch_menus();
        self.menu_bar = MenuBar {
            handle: Some(handle),
            set_for: None,
        };
        self.sync_menu();
    }

    /// The arrow keys step through the folder; Escape backs out of one thing at a time, and
    /// Return leaves the contact sheet as well. Command-= zooms in, as Command-+ does on
    /// keyboards where + takes Shift.
    pub fn key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        let mods = ev.mods;
        if mods.cmd && !mods.alt && !mods.ctrl && (ev.is_command('=') || ev.is_command('+')) {
            self.zoom_in(tx);
            return true;
        }
        if mods.cmd || mods.alt || mods.ctrl {
            return false;
        }
        let by = match ev.key {
            Key::Escape => return self.escape(tx),
            Key::Enter => return self.close_sheet(tx),
            Key::Left | Key::Up => -1,
            Key::Right | Key::Down => 1,
            _ => return false,
        };
        let stepped = self.step(by, tx);
        if stepped {
            self.time_slide(tx);
        }
        stepped
    }

    /// Whether there's nothing left to list, decode, export or hear back about, so a headless
    /// capture shows the photo.
    pub fn settled(&self) -> bool {
        self.listing.is_none()
            && self.exporting == 0
            && !self.making_default
            && (self.sidebar == Sidebar::Hidden || !self.thumbs.busy())
            && self.decode().is_none_or(Decode::done)
    }

    /// Takes in what background work has finished, lets an old notice go, notices the photo
    /// decoding and moves the slideshow on, returning whether the window changes. Then brings
    /// the menu bar up to date.
    pub fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        while let Some(done) = self.work.next_done() {
            changed |= match done {
                Done::Listed { source, photos } => self.listed(source, photos, tx),
                Done::Decoded { path, photo } => self.decoded(&path, photo),
                Done::Exported { to, result } => self.exported(&to, result, tx),
                Done::MadeDefault { result } => self.made_default(result, tx),
                Done::Thumbnail { path, jpeg } => match &self.cache {
                    Some(cache) => self.thumbs.made(cache, &path, jpeg),
                    None => false,
                },
            };
        }
        if self.notice.as_ref().is_some_and(|n| clock >= n.until) {
            self.notice = None;
            changed = true;
        }
        let ready = self.photo_size().is_some();
        if ready != self.ready {
            self.ready = ready;
            changed = true;
        }
        changed |= self.run_slideshow(clock, tx);
        self.redecode();
        self.close_when_faded(clock, tx);
        self.sync_menu();
        changed
    }

    /// The notice up at the bottom of the window, if there is one.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_ref().map(|n| n.text.as_str())
    }

    /// Puts `text` up at the bottom of the window for a few seconds.
    fn tell(&mut self, text: String, tx: &mut Tx) {
        let until = tx.clock() + NOTICE_FOR;
        self.notice = Some(Notice { text, until });
        tx.wake_at(until);
    }

    /// What the menus show for the window as it is.
    pub fn menu_shape(&self) -> menu::Shape {
        menu::Shape {
            viewer: self.viewer,
            photo: self.current.is_some(),
            recent: self.recent.clone(),
            openers: self.openers.apps.clone(),
            sidebar: self.sidebar,
            zoomable: self.zoomable(),
            fitted: self.zoom == Zoom::Fit,
            dock: self.dock,
            slideshow: self.slideshow.is_some(),
            full_screen: self.full_screen.get(),
            on_top: self.on_top,
        }
    }

    /// Sets the menu bar again if what it shows has changed.
    fn sync_menu(&mut self) {
        if self.menu_bar.handle.is_some() {
            let shape = self.menu_shape();
            self.menu_bar.sync(shape);
        }
    }
}

/// The window's title for a photo: its file name.
pub fn title(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}
