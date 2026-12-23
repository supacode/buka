//! The photos on disk: where those browsed come from (`Source`), which photos a folder holds, in
//! Finder's order (`folder`), and their thumbnails (`thumbs`).

pub mod folder;
pub mod thumbs;

use std::io;
use std::path::{Path, PathBuf};

/// Where the photos browsed come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A folder: the one a photo opened is in, or one dropped on the window.
    Folder(PathBuf),
    /// Photos and folders dropped together.
    Group(Vec<PathBuf>),
}

impl Source {
    /// Its photos: a folder's in Finder's order, and a group's in the order they came, with
    /// each folder's photos in its place. Only a folder of its own fails to be read; in a group,
    /// one that can't be read has no photos.
    pub fn photos(&self) -> io::Result<Vec<PathBuf>> {
        match self {
            Source::Folder(dir) => folder::list(dir),
            Source::Group(paths) => Ok(folder::gather(paths)),
        }
    }
}

/// Whether Picha takes `path` when it's dropped: a photo, or a folder to find photos in.
pub fn opens(path: &Path) -> bool {
    folder::is_photo(path) || path.is_dir()
}
