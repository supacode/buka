//! Which photo is on screen, among the others browsed: those in its folder, or in a folder or
//! group dropped on the window. Opening photos, stepping to the next or the one before, and
//! decoding those either side ahead, so a step shows the next one at once.
//!
//! A camera's photo, JPEG or HEIC, is decoded by ImageIO only as large as the stage shows it
//! (see `imageio`), and again as large as needed when it's zoomed in or the window grows, or
//! smaller when the window shrinks to well under it. Rune decodes the rest whole.

use std::io;
use std::path::{Path, PathBuf};

use rune::{ColorGamut, Image, ImageCache, Pixels, Tx};

use super::work::{Done, Work};
use super::{App, title};
use crate::error::Error;
use crate::i18n::t;
use crate::library::{Source, folder};
use crate::platform::imageio;
use crate::zoom::Zoom;

/// How much smaller than it's shown a camera's photo can be decoded before it's decoded again:
/// a twentieth, which doesn't show, and which keeps a decode a pixel short of what was asked for
/// from being asked for again and again.
const SOFT: f64 = 0.95;
/// How much larger than it's shown, fitted, it can be decoded before it's decoded smaller.
const WASTEFUL: u32 = 2;

/// A photo's decode, as far as it has got.
pub enum Decode {
    /// A camera's photo ImageIO is decoding, off the UI thread.
    Decoding,
    /// A camera's photo ImageIO has decoded.
    Photo(Photo),
    /// Rune's decode of any other photo, which says whether it's done and whether it failed.
    Image(Image),
    Failed(Error),
}

impl Decode {
    /// Whether it's done: decoded, at the size it's shown, or failed.
    pub fn done(&self) -> bool {
        match self {
            Decode::Decoding => false,
            Decode::Photo(photo) => !photo.redecoding,
            Decode::Failed(_) => true,
            Decode::Image(image) => image.is_ready() || image.error().is_some(),
        }
    }
}

/// A camera's photo, decoded only as large as it's shown.
pub struct Photo {
    pub pixels: Pixels,
    /// How many pixels were decoded, upright.
    pub decoded: [u32; 2],
    /// The photo's own size, upright.
    pub size: [u32; 2],
    /// Whether it's being decoded again, at another size, to take these pixels' place.
    redecoding: bool,
}

impl Photo {
    fn new(decoded: imageio::Decoded) -> Self {
        let mut photo = Photo {
            pixels: Pixels::new(),
            decoded: [0, 0],
            size: decoded.size,
            redecoding: false,
        };
        photo.set(decoded);
        photo
    }

    /// Puts `decoded` in place of the pixels there were: the same photo, simply sharper or
    /// smaller.
    fn set(&mut self, decoded: imageio::Decoded) {
        let gamut = if decoded.p3 {
            ColorGamut::DisplayP3
        } else {
            ColorGamut::Srgb
        };
        self.decoded = [decoded.width, decoded.height];
        self.pixels
            .set_gamut(decoded.width, decoded.height, decoded.rgba, gamut);
    }
}

/// The photos browsed, and where they came from.
pub(super) struct Browsed {
    pub(super) source: Source,
    /// In the source's order.
    pub(super) photos: Vec<PathBuf>,
}

/// Photos being listed, off the UI thread, and which to show once they're in.
pub(super) struct Listing {
    source: Source,
    show: Show,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Show {
    /// The photo already on screen, among the others in its folder.
    Current,
    /// The first photo listed, in place of the one on screen.
    First,
}

/// The photo on screen and those either side, decoding or decoded.
#[derive(Default)]
pub(super) struct Decodes(Vec<(PathBuf, Decode)>);

impl Decodes {
    fn get(&self, path: &Path) -> Option<&Decode> {
        self.0.iter().find(|(p, _)| p == path).map(|(_, d)| d)
    }

    /// Keeps the decodes of `wanted`, starting each it lacks with `start`, and lets go of any
    /// others.
    fn keep(&mut self, wanted: Vec<PathBuf>, mut start: impl FnMut(&Path) -> Decode) {
        self.0.retain(|(path, _)| wanted.contains(path));
        for path in wanted {
            if self.get(&path).is_none() {
                let decode = start(&path);
                self.0.push((path, decode));
            }
        }
    }

    fn get_mut(&mut self, path: &Path) -> Option<&mut Decode> {
        self.0.iter_mut().find(|(p, _)| p == path).map(|(_, d)| d)
    }

    /// Takes in what ImageIO decoded `path` as, if it's still wanted, returning whether it
    /// changed what's drawn. A photo decoded again that fails to be keeps the pixels it had.
    fn decoded(&mut self, path: &Path, photo: Result<imageio::Decoded, Error>) -> bool {
        let Some(decode) = self.get_mut(path) else {
            return false;
        };
        match (decode, photo) {
            (decode @ Decode::Decoding, Ok(photo)) => *decode = Decode::Photo(Photo::new(photo)),
            (decode @ Decode::Decoding, Err(why)) => *decode = Decode::Failed(why),
            (Decode::Photo(shown), Ok(photo)) => {
                shown.redecoding = false;
                shown.set(photo);
            }
            (Decode::Photo(shown), Err(_)) => {
                shown.redecoding = false;
                return false;
            }
            _ => return false,
        }
        true
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    #[cfg(test)]
    fn paths(&self) -> Vec<&Path> {
        self.0.iter().map(|(path, _)| path.as_path()).collect()
    }

    #[cfg(test)]
    fn done(&self) -> bool {
        self.0.iter().all(|(_, decode)| decode.done())
    }
}

impl App {
    /// Shows the photo at `path` in place of the one open, among the others in its folder.
    pub fn open(&mut self, path: PathBuf, tx: &mut Tx) {
        self.remember(&path);
        self.list(&path);
        self.fit_window(&path, tx);
        self.present(path, tx);
    }

    /// Opens what's dropped on the window or its Dock icon, or handed over by Finder's Open With.
    /// One photo opens among the others in its folder. A folder, or photos and folders together,
    /// are browsed by themselves from their first photo, once listed; until then, and if they
    /// have none, the photo on screen stays.
    pub fn open_files(&mut self, paths: &[PathBuf], tx: &mut Tx) {
        match paths {
            [] => {}
            [path] if !path.is_dir() => self.open(path.clone(), tx),
            [dir] => self.ask(Source::Folder(dir.clone()), Show::First),
            _ => self.ask(Source::Group(paths.to_vec()), Show::First),
        }
    }

    /// Shows the photo `by` places along among those browsed. Past either end there's nothing, and
    /// this returns false.
    pub fn step(&mut self, by: isize, tx: &mut Tx) -> bool {
        let Some(path) = self.neighbour(by).cloned() else {
            return false;
        };
        self.present(path, tx);
        true
    }

    /// Shows the photo at `i` among those browsed.
    pub fn go_to(&mut self, i: usize, tx: &mut Tx) {
        if let Some(path) = self.photos().get(i).cloned() {
            self.present(path, tx);
        }
    }

    /// The photos browsed: the open photo's folder's, in Finder's order, or those dropped.
    pub fn photos(&self) -> &[PathBuf] {
        self.browsed.as_ref().map_or(&[], |b| &b.photos)
    }

    /// The photo `by` places from the one on screen, if there's one there.
    pub fn neighbour(&self, by: isize) -> Option<&PathBuf> {
        let i = self.at?.checked_add_signed(by)?;
        self.photos().get(i)
    }

    /// Where the photo on screen is among those browsed, from 0, and how many there are.
    pub fn position(&self) -> Option<(usize, usize)> {
        Some((self.at?, self.photos().len()))
    }

    pub fn current(&self) -> Option<&Path> {
        self.current.as_deref()
    }

    /// Which of the photos shown the one on screen is, counting up: each is drawn afresh, so it
    /// never morphs out of the one before.
    pub fn shown(&self) -> u64 {
        self.shown
    }

    /// The decode of the photo on screen.
    pub fn decode(&self) -> Option<&Decode> {
        self.decodes.get(self.current.as_deref()?)
    }

    /// The paths of the photos decoding or decoded.
    #[cfg(test)]
    pub fn loaded(&self) -> Vec<&Path> {
        self.decodes.paths()
    }

    /// Whether the photos either side of the one on screen have decoded too, or failed to.
    #[cfg(test)]
    pub fn decoded_ahead(&self) -> bool {
        self.decodes.done()
    }

    /// Puts the photo at `path` on screen, with the window titled for it and the sidebar
    /// scrolled to it. It's simply there in place of the one before: nothing slides, fades or
    /// springs, the sidebar's scroll included.
    pub(super) fn present(&mut self, path: PathBuf, tx: &mut Tx) {
        tx.instant();
        tx.set_title(title(&path));
        self.show(path);
        self.reveal(tx);
    }

    /// Puts the photo at `path` on screen.
    pub(super) fn show(&mut self, path: PathBuf) {
        self.openers.find(&path);
        if self.current.as_ref() != Some(&path) {
            // Every photo opens fitted.
            self.zoom = Zoom::Fit;
            self.grab = None;
            self.shown += 1;
        }
        self.at = self.photos().iter().position(|p| *p == path);
        self.current = Some(path);
        self.load();
        self.want_thumbs();
    }

    /// Leaves the window with no photo on screen.
    pub(super) fn show_nothing(&mut self) {
        self.current = None;
        self.at = None;
        self.shown += 1;
        self.decodes.clear();
    }

    /// Starts decoding the photo on screen and those either side, each as large as the stage
    /// shows it, and lets go of any others.
    fn load(&mut self) {
        let wanted = [self.current.as_ref(), self.neighbour(-1), self.neighbour(1)]
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        let inside = self.stage_pixels();
        let (cache, work) = (self.cache.as_ref(), &self.work);
        self.decodes
            .keep(wanted, |path| start(cache, work, path, inside));
    }

    /// Decodes the camera's photo on screen again if it's shown much larger or smaller than it
    /// was decoded: zoomed in, or with the window grown, it would show soft; fitted to a window
    /// made much smaller, it would hold pixels it doesn't show.
    pub(super) fn redecode(&mut self) {
        let Some(path) = self.current.clone() else {
            return;
        };
        let Some(Decode::Photo(photo)) = self.decodes.get(&path) else {
            return;
        };
        let inside = self.needed(photo.size);
        let Some(Decode::Photo(photo)) = self.decodes.get_mut(&path) else {
            return;
        };
        if photo.redecoding {
            return;
        }
        let want = imageio::longest_inside(photo.size, inside);
        let have = photo.decoded[0].max(photo.decoded[1]);
        let soft = f64::from(have) < f64::from(want) * SOFT;
        let wasteful = self.zoom == Zoom::Fit && have > want * WASTEFUL;
        if soft || wasteful {
            photo.redecoding = true;
            decode(&self.work, &path, inside);
        }
    }

    /// The pixels a photo `size` pixels needs decoded to show sharp as it's zoomed: fitted, the
    /// stage's; zoomed, as many as there are on screen to each of its own, up to all of them.
    fn needed(&self, size: [u32; 2]) -> [u32; 2] {
        match self.zoom {
            Zoom::Fit => self.stage_pixels(),
            Zoom::At { scale, .. } => {
                let on_screen = (scale * self.backing).min(1.0);
                let longest = (size[0].max(size[1]) as f32 * on_screen).ceil() as u32;
                [longest, longest]
            }
        }
    }

    /// Lists the folder `path` is in. A different folder from the one browsed before takes its
    /// place only once it's read; until then the photo has nothing either side.
    pub(super) fn list(&mut self, path: &Path) {
        let Some(dir) = path.parent() else {
            return;
        };
        let source = Source::Folder(dir.to_path_buf());
        if self.browsed.as_ref().is_some_and(|b| b.source != source) {
            self.browsed = None;
        }
        self.ask(source, Show::Current);
    }

    /// Lists `source`'s photos off the UI thread, to `show` one once they're in.
    fn ask(&mut self, source: Source, show: Show) {
        let asked = source.clone();
        self.listing = Some(Listing { source, show });
        self.work.spawn(move || {
            let photos = asked.photos();
            Done::Listed {
                source: asked,
                photos,
            }
        });
    }

    pub(super) fn listed(
        &mut self,
        source: Source,
        photos: io::Result<Vec<PathBuf>>,
        tx: &mut Tx,
    ) -> bool {
        let Some(Listing { show, .. }) = self.listing.take_if(|l| l.source == source) else {
            // Something else was opened since this was asked for.
            return false;
        };
        match (show, photos) {
            (Show::Current, photos) => {
                // A folder that can't be read leaves the photo open with nothing either side.
                self.browsed = photos.ok().map(|photos| Browsed { source, photos });
                if let Some(path) = self.current.clone() {
                    self.show(path);
                }
            }
            (Show::First, Ok(photos)) if !photos.is_empty() => {
                let first = photos[0].clone();
                self.browsed = Some(Browsed { source, photos });
                self.fit_window(&first, tx);
                self.present(first, tx);
            }
            (Show::First, unread) => self.tell(nothing_in(&source, unread.err()), tx),
        }
        true
    }

    /// Takes in a photo ImageIO decoded, returning whether it's the one on screen.
    pub(super) fn decoded(&mut self, path: &Path, photo: Result<imageio::Decoded, Error>) -> bool {
        // The window may have moved on from this photo while it was decoding.
        self.decodes.decoded(path, photo) && self.current.as_deref() == Some(path)
    }
}

/// What to say when `source`, dropped, has no photos to show: `why`, if it couldn't be read.
fn nothing_in(source: &Source, why: Option<io::Error>) -> String {
    match (source, why) {
        (Source::Folder(dir), Some(why)) => {
            t!(
                "notice.unreadable",
                name = title(dir),
                reason = Error::from(why)
            )
        }
        (Source::Folder(dir), None) => t!("notice.no_photos_in", name = title(dir)),
        (Source::Group(_), _) => t!("notice.no_photos_dropped").to_string(),
    }
}

/// Starts decoding the photo at `path`: a camera's with ImageIO, as large as fits `inside`
/// pixels; any other whole with Rune.
fn start(cache: Option<&ImageCache>, work: &Work, path: &Path, inside: [u32; 2]) -> Decode {
    if folder::is_cameras(path) {
        decode(work, path, inside);
        return Decode::Decoding;
    }
    match cache {
        // The size and scale matter only to SVGs, which Picha doesn't open. Its texture is made
        // ahead too, so stepping to it draws it at once: otherwise the GPU has it only once it's
        // first drawn, and the stage is empty for a frame or two in between.
        Some(cache) => {
            let image = cache.file(path, 0.0, 1.0);
            image.warm();
            Decode::Image(image)
        }
        None => Decode::Failed(Error::NotReady),
    }
}

/// Decodes the camera's photo at `path` with ImageIO, as large as fits `inside` pixels, off the
/// UI thread.
fn decode(work: &Work, path: &Path, inside: [u32; 2]) {
    let path = path.to_path_buf();
    work.spawn(move || {
        let photo = std::fs::read(&path)
            .map_err(Error::from)
            .and_then(|bytes| imageio::decode(&bytes, inside));
        Done::Decoded { path, photo }
    });
}
