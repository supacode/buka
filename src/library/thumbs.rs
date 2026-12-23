//! Thumbnails of the photos browsed, for the sidebar and the contact sheet.
//! macOS's ImageIO makes them, a few at a time on threads of their own, those nearest the photo
//! on screen first.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rune::{Image, ImageCache};

use super::Source;
use crate::error::Error;
use crate::platform::imageio;

/// Pixels along a thumbnail's longer side: enough for the contact sheet's on a Retina screen.
pub const PIXELS: u32 = 320;

/// How many threads make thumbnails at once.
const WORKERS: usize = 3;

pub enum Thumb {
    Making,
    /// Rune's decode of it, which says whether it's done.
    Made(Image),
    Failed,
}

/// What a worker does with a thumbnail it's made: hands it to the window, returning false once
/// there's no window to take it.
pub type Deliver = Arc<dyn Fn(PathBuf, Result<Vec<u8>, Error>) -> bool + Send + Sync>;

#[derive(Default)]
pub struct Thumbs {
    /// Where the photos they're of came from.
    source: Option<Source>,
    made: HashMap<PathBuf, Thumb>,
    /// The photos waiting for theirs, the next one in front.
    queue: Arc<Mutex<VecDeque<PathBuf>>>,
    /// Counts up as thumbnails land, so the lists showing them build again.
    version: u64,
}

impl Thumbs {
    /// Asks for thumbnails of `photos`, `source`'s in order, for those that haven't one; those
    /// nearest `at` come first. A source other than the one before lets that one's go.
    pub fn want(
        &mut self,
        source: &Source,
        photos: &[PathBuf],
        at: Option<usize>,
        deliver: &Deliver,
    ) {
        let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if self.source.as_ref() != Some(source) {
            self.source = Some(source.clone());
            self.made.clear();
            queue.clear();
            self.version += 1;
        }
        let idle = queue.is_empty();
        for path in photos {
            if !self.made.contains_key(path) {
                self.made.insert(path.clone(), Thumb::Making);
                queue.push_back(path.clone());
            }
        }
        if queue.is_empty() {
            return;
        }
        let at = at.unwrap_or(0);
        let place: HashMap<&PathBuf, usize> =
            photos.iter().enumerate().map(|(i, p)| (p, i)).collect();
        queue
            .make_contiguous()
            .sort_by_key(|path| place.get(path).map_or(usize::MAX, |i| i.abs_diff(at)));
        drop(queue);
        if idle {
            for _ in 0..WORKERS {
                let (queue, deliver) = (self.queue.clone(), deliver.clone());
                std::thread::spawn(move || work(&queue, &deliver));
            }
        }
    }

    /// Takes in the thumbnail of `path` a worker made, decoding it with `cache`. Returns
    /// whether it's one still wanted.
    pub fn made(&mut self, cache: &ImageCache, path: &Path, jpeg: Result<Vec<u8>, Error>) -> bool {
        let Some(thumb) = self.made.get_mut(path) else {
            return false;
        };
        *thumb = match jpeg {
            Ok(bytes) => Thumb::Made(cache.load(bytes)),
            Err(_) => Thumb::Failed,
        };
        self.version += 1;
        true
    }

    /// The thumbnail of `path`, if it's been asked for.
    pub fn get(&self, path: &Path) -> Option<&Thumb> {
        self.made.get(path)
    }

    /// Whether any thumbnail is still being made or decoded.
    pub fn busy(&self) -> bool {
        self.made.values().any(|thumb| match thumb {
            Thumb::Making => true,
            Thumb::Made(image) => !image.is_ready() && image.error().is_none(),
            Thumb::Failed => false,
        })
    }

    pub fn version(&self) -> u64 {
        self.version
    }
}

/// Makes thumbnails of what's in `queue` until it's empty.
fn work(queue: &Mutex<VecDeque<PathBuf>>, deliver: &Deliver) {
    loop {
        let next = queue.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
        let Some(path) = next else {
            return;
        };
        let jpeg = imageio::thumbnail(&path, PIXELS);
        if !deliver(path, jpeg) {
            return;
        }
    }
}
