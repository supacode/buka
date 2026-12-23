//! Which photo is on screen, among the others in its folder: opening one, stepping to the next
//! or the one before, and decoding those either side ahead, so a step shows the next one at once.

use std::io;
use std::path::{Path, PathBuf};

use rune::{Image, ImageCache, Tx};

use super::work::Done;
use super::{App, title};
use crate::error::Error;
use crate::library::folder;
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

/// How the photo on screen came there, which is how it's shown arriving.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Arrival {
    /// Opened, or picked where its place in the folder doesn't show: it's simply there.
    #[default]
    InPlace,
    /// From the photo before it in the folder, as the right arrow steps.
    Next,
    /// From the photo after it, as the left arrow steps.
    Previous,
}

impl Arrival {
    /// The way a step from the photo at `from` in the folder to the one at `to` goes.
    fn between(from: Option<usize>, to: usize) -> Arrival {
        match from {
            Some(at) if to > at => Arrival::Next,
            Some(at) if to < at => Arrival::Previous,
            _ => Arrival::InPlace,
        }
    }
}

/// The photos in the open photo's folder.
pub(super) struct Folder {
    pub(super) dir: PathBuf,
    /// In Finder's order.
    pub(super) photos: Vec<PathBuf>,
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
        self.present(path, Arrival::InPlace, tx);
    }

    /// Photos macOS asks Photofix to open: from Finder's Open With, or dropped on its Dock icon.
    /// Photofix has one window, so it shows the first.
    pub fn open_files(&mut self, paths: &[PathBuf], tx: &mut Tx) {
        if let Some(path) = paths.first() {
            self.open(path.clone(), tx);
        }
    }

    /// Shows the photo `by` places along in the folder. Past either end there's nothing, and
    /// this returns false.
    pub fn step(&mut self, by: isize, tx: &mut Tx) -> bool {
        let Some(path) = self.neighbour(by).cloned() else {
            return false;
        };
        let arrival = if by > 0 {
            Arrival::Next
        } else {
            Arrival::Previous
        };
        self.present(path, arrival, tx);
        true
    }

    /// Shows the photo at `i` in the folder, arriving from the side it's on.
    pub fn go_to(&mut self, i: usize, tx: &mut Tx) {
        self.go_to_arriving(i, Arrival::between(self.at, i), tx);
    }

    pub(super) fn go_to_arriving(&mut self, i: usize, arrival: Arrival, tx: &mut Tx) {
        if let Some(path) = self.photos().get(i).cloned() {
            self.present(path, arrival, tx);
        }
    }

    /// The photos in the open photo's folder, in Finder's order.
    pub fn photos(&self) -> &[PathBuf] {
        self.folder.as_ref().map_or(&[], |f| &f.photos)
    }

    /// The photo `by` places from the one on screen, if the folder has one there.
    pub fn neighbour(&self, by: isize) -> Option<&PathBuf> {
        let i = self.at?.checked_add_signed(by)?;
        self.photos().get(i)
    }

    /// Where the photo on screen is in its folder, from 0, and how many photos the folder has.
    pub fn position(&self) -> Option<(usize, usize)> {
        Some((self.at?, self.photos().len()))
    }

    pub fn current(&self) -> Option<&Path> {
        self.current.as_deref()
    }

    /// How the photo on screen came there, and which of the photos shown it is, counting up:
    /// each is drawn afresh, so it never morphs out of the one before.
    pub fn arrival(&self) -> (Arrival, u64) {
        (self.arrival, self.shown)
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
    /// scrolled to it.
    pub(super) fn present(&mut self, path: PathBuf, arrival: Arrival, tx: &mut Tx) {
        tx.set_title(title(&path));
        self.show(path, arrival);
        self.reveal(tx);
    }

    /// Puts the photo at `path` on screen, arriving `arrival` if it's another than the one there.
    pub(super) fn show(&mut self, path: PathBuf, arrival: Arrival) {
        self.openers.find(&path);
        if self.current.as_ref() != Some(&path) {
            // Every photo opens fitted.
            self.zoom = Zoom::Fit;
            self.grab = None;
            self.arrival = arrival;
            self.shown += 1;
        }
        self.at = self
            .folder
            .as_ref()
            .and_then(|f| f.photos.iter().position(|p| *p == path));
        self.current = Some(path);
        self.load();
        self.want_thumbs();
    }

    /// Leaves the window with no photo on screen.
    pub(super) fn show_nothing(&mut self) {
        self.current = None;
        self.at = None;
        self.arrival = Arrival::InPlace;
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

    /// Lists the folder `path` is in. A different folder from the one listed before takes its
    /// place only once it's read; until then the photo has nothing either side.
    pub(super) fn list(&mut self, path: &Path) {
        let Some(dir) = path.parent().map(Path::to_path_buf) else {
            return;
        };
        if self.folder.as_ref().is_some_and(|f| f.dir != dir) {
            self.folder = None;
        }
        self.listing = Some(dir.clone());
        self.work.spawn(move || {
            let photos = folder::list(&dir);
            Done::Listed { dir, photos }
        });
    }

    pub(super) fn listed(&mut self, dir: PathBuf, photos: io::Result<Vec<PathBuf>>) -> bool {
        if self.listing.as_ref() != Some(&dir) {
            // Another photo was opened, from another folder, since this was asked for.
            return false;
        }
        self.listing = None;
        // A folder that can't be read leaves the photo open with nothing either side.
        self.folder = photos.ok().map(|photos| Folder { dir, photos });
        if let Some(path) = self.current.clone() {
            self.show(path, Arrival::InPlace);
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

/// Starts decoding the photo at `path`: Rune decodes most photos itself, and macOS rewrites a
/// HEIC as a JPEG for it first.
fn start(cache: Option<&ImageCache>, work: &super::work::Work, path: &Path) -> Decode {
    let Some(cache) = cache else {
        return Decode::Failed(Error::NotReady);
    };
    if !folder::is_heic(path) {
        // The size and scale matter only to SVGs, which Photofix doesn't open.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_arrives_from_the_side_it_comes_from() {
        assert_eq!(Arrival::between(Some(2), 5), Arrival::Next);
        assert_eq!(Arrival::between(Some(2), 0), Arrival::Previous);
        assert_eq!(Arrival::between(Some(2), 2), Arrival::InPlace);
        assert_eq!(Arrival::between(None, 2), Arrival::InPlace);
    }
}
