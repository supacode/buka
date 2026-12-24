//! The View menu: what's beside the photo or in its place, how big it's drawn, whether the dock
//! shows, the slideshow and full screen.

use std::path::Path;

use rune::{Drag, GesturePhase, MagnifyEvent, Phase, Spring, Tx, WheelEvent, WindowHandle, tok};

use super::App;
use crate::library::thumbs::Thumb;
use crate::platform::{appkit, imageio};
use crate::ui;
use crate::zoom::{self, Zoom};

/// How long the slideshow shows each photo, in seconds.
const SLIDE_FOR: f64 = 4.0;

/// How the window fades out as Escape closes it: Rune's spring for what leaves quickly, 0.2 s
/// with no bounce.
const FADE_OUT: Spring = tok::motion::SNAP_EXIT;
/// How long after Escape the faded window closes, in seconds: as the fade ends.
const CLOSE_AFTER: f64 = 0.2;

/// What's beside the photo, or in its place, as the View menu's first items choose.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sidebar {
    #[default]
    Hidden,
    /// The folder's photos, down the window's left side.
    Thumbnails,
    /// The folder's photos in a grid, in the photo's place.
    ContactSheet,
}

/// A slideshow running.
pub(super) struct Slideshow {
    /// When the next photo comes, on the frame clock.
    next: f64,
    /// Whether the window was full screen before, so it stays so after.
    was_full_screen: bool,
    /// Whether the window has gone full screen for it: leaving full screen after that ends it.
    entered: bool,
}

// The sidebar and the contact sheet.
impl App {
    pub fn sidebar(&self) -> Sidebar {
        self.sidebar
    }

    /// Shows the sidebar `to` chooses, or the contact sheet, or neither.
    pub fn set_sidebar(&mut self, to: Sidebar, tx: &mut Tx) {
        if to == Sidebar::ContactSheet && self.sidebar != Sidebar::ContactSheet {
            self.before_sheet = self.sidebar;
        }
        self.sidebar = to;
        self.want_thumbs();
        self.reveal(tx);
    }

    /// Shows the photo at `i`, picked on the contact sheet, in the sheet's place.
    pub fn pick_from_sheet(&mut self, i: usize, tx: &mut Tx) {
        self.go_to(i, tx);
        self.close_sheet(tx);
    }

    /// Leaves the contact sheet for the photo picked on it, returning whether it was up.
    pub(super) fn close_sheet(&mut self, tx: &mut Tx) -> bool {
        if self.sidebar != Sidebar::ContactSheet {
            return false;
        }
        self.sidebar = self.before_sheet;
        self.reveal(tx);
        true
    }

    /// Scrolls the sidebar or the contact sheet to the photo on screen.
    pub(super) fn reveal(&self, tx: &mut Tx) {
        let Some(at) = self.at else {
            return;
        };
        match self.sidebar {
            Sidebar::Hidden => {}
            Sidebar::Thumbnails => tx.scroll_into_view_in("sidebar", ui::thumb_key(at)),
            Sidebar::ContactSheet => tx.scroll_into_view_in("sheet", ui::cell_key(at)),
        }
    }

    /// The thumbnail of `path`, if it's been asked for.
    pub fn thumb(&self, path: &Path) -> Option<&Thumb> {
        self.thumbs.get(path)
    }

    /// Counts up as thumbnails land.
    pub fn thumbs_version(&self) -> u64 {
        self.thumbs.version()
    }

    /// Asks for the thumbnails of the photos browsed that haven't one, while the sidebar or the
    /// contact sheet shows them.
    pub(super) fn want_thumbs(&mut self) {
        if self.sidebar == Sidebar::Hidden {
            return;
        }
        let Some(browsed) = &self.browsed else {
            return;
        };
        let deliver = self.work.thumbnails();
        self.thumbs
            .want(&browsed.source, &browsed.photos, self.at, &deliver);
    }
}

// Zoom.
impl App {
    pub fn zoom(&self) -> Zoom {
        self.zoom
    }

    /// The photo on screen's size in pixels, once it's decoded: its own, however small it was
    /// decoded.
    pub fn photo_size(&self) -> Option<[f32; 2]> {
        let [w, h] = match self.decode()? {
            super::Decode::Photo(photo) => photo.size,
            super::Decode::Image(image) if image.error().is_none() => image.size()?,
            _ => return None,
        };
        Some([w as f32, h as f32])
    }

    /// The view says how large the stage is, in points, which only it is told.
    pub fn saw_stage(&self, size: [f32; 2]) {
        self.stage.set(size);
    }

    /// The stage's size in pixels, on the sharpest screen.
    pub(super) fn stage_pixels(&self) -> [u32; 2] {
        let [w, h] = self.stage.get();
        let pixels = |points: f32| ((points * self.backing).ceil() as u32).max(1);
        [pixels(w), pixels(h)]
    }

    /// Whether there's a photo on screen to zoom.
    pub fn zoomable(&self) -> bool {
        self.photo_size().is_some()
            && self.sidebar != Sidebar::ContactSheet
            && self.slideshow.is_none()
    }

    pub fn zoom_in(&mut self, tx: &mut Tx) {
        self.zoom_by(zoom::STEP, tx);
    }

    pub fn zoom_out(&mut self, tx: &mut Tx) {
        self.zoom_by(1.0 / zoom::STEP, tx);
    }

    pub fn zoom_to_fit(&mut self, _tx: &mut Tx) {
        self.zoom = Zoom::Fit;
        self.grab = None;
    }

    /// Shows the photo a point to a pixel.
    pub fn actual_size(&mut self, tx: &mut Tx) {
        self.on_stage(tx, true, |zoom, stage, photo| zoom.actual(stage, photo));
    }

    fn zoom_by(&mut self, factor: f32, tx: &mut Tx) {
        if self.zoomable() {
            self.on_stage(tx, true, move |zoom, stage, photo| {
                zoom.by(factor, None, stage, photo)
            });
        }
    }

    /// A pinch, or Control and the scroll wheel, zooms about the pointer. A pinch that ends
    /// with the photo smaller than fitted lets it back to fitted.
    pub fn pinch(&mut self, e: MagnifyEvent, tx: &mut Tx) -> bool {
        if !self.zoomable() {
            return false;
        }
        let ends = e.wheel || matches!(e.phase, GesturePhase::Ended);
        self.on_stage(tx, ends, move |zoom, stage, photo| {
            let zoomed = zoom.by(1.0 + e.delta, Some([e.x, e.y]), stage, photo);
            if ends {
                zoomed.settled(stage, photo)
            } else {
                zoomed
            }
        });
        true
    }

    /// Scrolling moves a zoomed photo about.
    pub fn scroll(&mut self, e: WheelEvent, tx: &mut Tx) -> bool {
        if self.zoom == Zoom::Fit || !self.zoomable() {
            return false;
        }
        self.on_stage(tx, false, move |zoom, stage, photo| {
            zoom.moved([e.dx, e.dy], stage, photo)
        });
        true
    }

    /// Dragging moves a zoomed photo about.
    pub fn drag(&mut self, d: &Drag, tx: &mut Tx) {
        if self.zoom == Zoom::Fit {
            return;
        }
        match d.phase {
            Phase::Down => self.grab = Some(self.zoom),
            Phase::Move => {
                if let Some(from) = self.grab {
                    let by = [d.dx, d.dy];
                    self.on_stage(tx, false, move |_, stage, photo| {
                        from.moved(by, stage, photo)
                    });
                }
            }
            Phase::Up => self.grab = None,
        }
    }

    /// Whether the photo is being dragged.
    pub fn grabbing(&self) -> bool {
        self.grab.is_some()
    }

    /// A double tap with two fingers shows the photo a point to a pixel about where it was
    /// tapped, or fits it again.
    pub fn smart_magnify(&mut self, x: f32, y: f32, tx: &mut Tx) -> bool {
        if !self.zoomable() {
            return false;
        }
        if self.zoom != Zoom::Fit {
            self.zoom = Zoom::Fit;
            return true;
        }
        self.on_stage(tx, true, move |zoom, stage, photo| {
            zoom.by(1.0 / zoom.scale(stage, photo), Some([x, y]), stage, photo)
        });
        true
    }

    /// Sets the zoom to what `to` makes of it, from the size of the stage the photo is drawn on
    /// and the photo's, once the window is laid out. The photo springs there if `animate`, as
    /// when zoomed from the menu; otherwise it's there at once, under the fingers moving it.
    fn on_stage(
        &mut self,
        tx: &mut Tx,
        animate: bool,
        to: impl FnOnce(Zoom, [f32; 2], [f32; 2]) -> Zoom + 'static,
    ) {
        tx.read_layout("stage", move |s: &mut Self, rect, tx| {
            if let (Some([_, _, w, h]), Some(photo)) = (rect, s.photo_size()) {
                s.zoom = to(s.zoom, [w, h], photo);
                if animate {
                    tx.animated();
                } else {
                    tx.instant();
                }
            }
        });
    }
}

// The dock, the slideshow and full screen.
impl App {
    /// Whether the dock floats over the photo.
    pub fn dock_visible(&self) -> bool {
        self.dock
            && self.current.is_some()
            && self.slideshow.is_none()
            && self.sidebar != Sidebar::ContactSheet
    }

    /// Hides the dock, or shows it again.
    pub fn toggle_dock(&mut self, _tx: &mut Tx) {
        self.dock = !self.dock;
    }

    pub fn in_slideshow(&self) -> bool {
        self.slideshow.is_some()
    }

    /// Starts the slideshow: full screen, each photo in the folder in turn from this one, and
    /// round again after the last, until Escape. Chosen again, it stops.
    pub fn slideshow(&mut self, tx: &mut Tx) {
        if self.slideshow.is_some() {
            self.stop_slideshow(tx);
            return;
        }
        if self.current.is_none() {
            return;
        }
        self.slideshow = Some(Slideshow {
            next: 0.0,
            was_full_screen: self.full_screen.get(),
            entered: false,
        });
        self.zoom = Zoom::Fit;
        self.grab = None;
        self.time_slide(tx);
        tx.set_full_screen(true);
        tx.set_keep_awake(true);
    }

    pub(super) fn stop_slideshow(&mut self, tx: &mut Tx) {
        if let Some(show) = self.slideshow.take() {
            if !show.was_full_screen {
                tx.set_full_screen(false);
            }
            tx.set_keep_awake(false);
        }
    }

    /// Gives the photo on screen its full time in the slideshow, if one's running.
    pub(super) fn time_slide(&mut self, tx: &mut Tx) {
        if let Some(show) = &mut self.slideshow {
            show.next = tx.clock() + SLIDE_FOR;
            tx.wake_at(show.next);
        }
    }

    /// Moves the slideshow on to the next photo once this one's had its time, or ends it if full
    /// screen was left another way than Escape, as with the green button. Returns whether the
    /// window changes.
    pub(super) fn run_slideshow(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let Some(show) = &mut self.slideshow else {
            return false;
        };
        if self.full_screen.get() {
            show.entered = true;
        } else if show.entered {
            self.stop_slideshow(tx);
            return true;
        }
        if clock < show.next {
            return false;
        }
        // The next photo, and after the last, the first: each simply there, as a step's is.
        if !self.step(1, tx) {
            self.go_to(0, tx);
        }
        self.time_slide(tx);
        true
    }

    /// The view says whether the window is full screen, which only it is told.
    pub fn saw_full_screen(&self, full_screen: bool) {
        self.full_screen.set(full_screen);
    }

    pub fn toggle_full_screen(&mut self, tx: &mut Tx) {
        tx.toggle_full_screen();
    }

    /// Escape backs out of one thing at a time: the slideshow, the contact sheet, full screen,
    /// and then the window itself, which fades out and closes, and Picha quits with it.
    pub(super) fn escape(&mut self, tx: &mut Tx) -> bool {
        if self.slideshow.is_some() {
            self.stop_slideshow(tx);
            return true;
        }
        if self.close_sheet(tx) {
            return true;
        }
        if self.full_screen.get() {
            tx.set_full_screen(false);
        } else {
            self.fade_out(tx);
        }
        true
    }

    /// Fades the window out, to close it once it has (`close_when_faded`). Under Reduce Motion
    /// it's gone at once.
    fn fade_out(&mut self, tx: &mut Tx) {
        if self.closing_at.is_some() {
            return;
        }
        tx.motion(FADE_OUT);
        tx.set_window_opacity(0.0);
        let at = tx.clock() + CLOSE_AFTER;
        self.closing_at = Some(at);
        tx.wake_at(at);
    }

    /// Closes the window once Escape has faded it out.
    pub(super) fn close_when_faded(&mut self, clock: f64, tx: &mut Tx) {
        if self.closing_at.is_some_and(|at| clock >= at) {
            self.closing_at = None;
            tx.close_window();
        }
    }

    /// Lets the app float the window on top, and floats it if Float on Top was left on.
    pub fn attach_window(&mut self, window: WindowHandle) {
        if self.on_top {
            window.set_always_on_top(true);
        }
        self.window = Some(window);
    }

    /// Floats the window on top of other apps' windows, or stops it, and remembers which for the
    /// next photo opened.
    pub fn toggle_on_top(&mut self, _tx: &mut Tx) {
        self.on_top = !self.on_top;
        appkit::note_floats_on_top(self.on_top);
        if let Some(window) = &self.window {
            window.set_always_on_top(self.on_top);
        }
    }
}

/// How much of the screen's room a photo's window takes at most, across and down, so it opens
/// with a little of the desktop around it.
const FILL: f32 = 0.9;

/// The window's content size for a photo meant to be seen `natural` points large, on a screen
/// with `room` points for it, past `beside` points of sidebar: as large as the photo's meant to
/// be and in its shape, as far as the room goes, and never smaller than the window can be made.
pub fn window_for(natural: [f32; 2], room: [f32; 2], beside: f32) -> (f32, f32) {
    let most = [room[0] * FILL - beside, room[1] * FILL];
    let scale = (most[0] / natural[0]).min(most[1] / natural[1]).min(1.0);
    let (w, h) = (
        (natural[0] * scale).round() + beside,
        (natural[1] * scale).round(),
    );
    (w.max(crate::MIN_SIZE.0), h.max(crate::MIN_SIZE.1))
}

// The window's size.
impl App {
    /// Shapes the window to the photo at `path` as it's opened, from Finder, File > Open or a
    /// drop, so a wide photo opens in a wide window: as large as it's meant to be seen, as far as
    /// the screen has room. Stepping through the folder keeps the window as it is, and in full
    /// screen and the slideshow there's no window to shape. It's simply that size, as the photo
    /// is simply there; the window's first photo opens it in the middle of the screen.
    pub(super) fn fit_window(&mut self, path: &Path, tx: &mut Tx) {
        if self.full_screen.get() || self.slideshow.is_some() {
            return;
        }
        let (Some(natural), Some(room)) = (imageio::natural_size(path), appkit::room()) else {
            return;
        };
        let beside = if self.sidebar == Sidebar::Thumbnails {
            ui::SIDEBAR_W + 1.0
        } else {
            0.0
        };
        let (w, h) = window_for(natural, room, beside);
        // So the photo decodes for the stage it's about to have, not the one it's leaving.
        self.stage.set([w - beside, h]);
        tx.resize_window_instant((w, h));
        if self.shown == 0 {
            tx.center_window();
        }
    }
}
