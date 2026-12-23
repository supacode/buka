//! Which photo is on screen, among the others browsed: those in its folder, or in a folder or
//! group dropped on the window. Opening photos, stepping to the next or the one before, and
//! decoding those either side ahead, so a step shows the next one at once.

use std::io;
use std::path::{Path, PathBuf};

use rune::{Image, ImageCache, Tx};

use super::work::Done;
use super::{App, title};
use crate::error::Error;
use crate::i18n::t;
use crate::library::{Source, folder};
use crate::platform::imageio;
use crate::zoom::Zoom;

/// A photo's decode, as far as it has got.
pub enum Decode {
    /// A HEIC being rewritten for Rune, off the UI thread.
    Converting,
    /// Rune's decode, which says whether it's done and whether it failed.
    Image(Image),
    Failed(Error),
}

impl Decode {
    /// Whether it's done: decoded, or failed.
    pub fn done(&self) -> bool {
        match self {
            Decode::Converting => false,
            Decode::Image(image) => image.is_ready() || image.error().is_some(),
            Decode::Failed(_) => true,
        }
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

    /// Takes in the JPEG macOS rewrote `path` as, if it's still wanted, returning whether it was.
    fn converted(&mut self, cache: &ImageCache, path: &Path, jpeg: Result<Vec<u8>, Error>) -> bool {
        let Some((_, decode)) = self
            .0
            .iter_mut()
            .find(|(p, d)| p == path && matches!(d, Decode::Converting))
        else {
            return false;
        };
        *decode = match jpeg {
            Ok(bytes) => Decode::Image(cache.load(bytes)),
            Err(why) => Decode::Failed(why),
        };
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

    /// Starts decoding the photo on screen and those either side, and lets go of any others.
    fn load(&mut self) {
        let wanted = [self.current.as_ref(), self.neighbour(-1), self.neighbour(1)]
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        let (cache, work) = (self.cache.as_ref(), &self.work);
        self.decodes.keep(wanted, |path| start(cache, work, path));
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
                self.present(first, tx);
            }
            (Show::First, unread) => self.tell(nothing_in(&source, unread.err()), tx),
        }
        true
    }

    /// Takes in a HEIC macOS rewrote, returning whether it's the photo on screen.
    pub(super) fn converted(&mut self, path: &Path, jpeg: Result<Vec<u8>, Error>) -> bool {
        let Some(cache) = &self.cache else {
            return false;
        };
        // The window may have moved on from this photo while it was converting.
        self.decodes.converted(cache, path, jpeg) && self.current.as_deref() == Some(path)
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

/// Starts decoding the photo at `path`: Rune decodes most photos itself, and macOS rewrites a
/// HEIC as a JPEG for it first.
fn start(cache: Option<&ImageCache>, work: &super::work::Work, path: &Path) -> Decode {
    let Some(cache) = cache else {
        return Decode::Failed(Error::NotReady);
    };
    if !folder::is_heic(path) {
        // The size and scale matter only to SVGs, which Picha doesn't open.
        return Decode::Image(cache.file(path, 0.0, 1.0));
    }
    let path = path.to_path_buf();
    work.spawn(move || {
        let jpeg = std::fs::read(&path)
            .map_err(Error::from)
            .and_then(|bytes| imageio::to_jpeg(&bytes));
        Done::Converted { path, jpeg }
    });
    Decode::Converting
}
