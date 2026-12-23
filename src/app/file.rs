//! The File menu. Photofix only views photos: the rest hands the photo on screen to macOS, or to
//! the app of macOS's that does the job.

use std::path::Path;

use rune::{FileDialogOptions, Share, TrashError, Tx};

use super::browse::Arrival;
use super::work::Done;
use super::{App, title};
use crate::error::Error;
use crate::i18n::{self, key, t};
use crate::library::folder;
use crate::platform::appkit::{self, Opener};
use crate::platform::{apps, sips};

/// How many files Open Recent lists when macOS doesn't keep the list, as when Photofix runs
/// outside its app bundle.
const RECENT_MAX: usize = 10;

/// The apps that can open the photo on screen, for Open With, asked of macOS once for each kind
/// of photo.
#[derive(Default)]
pub(super) struct Openers {
    pub(super) apps: Vec<Opener>,
    /// The kind of photo they're for, by its extension.
    kind: Option<String>,
}

impl Openers {
    /// Asks macOS which apps open photos of `path`'s kind, unless it was asked for this kind
    /// last.
    pub(super) fn find(&mut self, path: &Path) {
        let kind = path
            .extension()
            .map(|ext| ext.to_string_lossy().to_lowercase());
        if kind.is_some() && kind == self.kind {
            return;
        }
        self.apps = appkit::openers(path);
        self.kind = kind;
    }
}

impl App {
    /// Asks for a photo with the Open dialog.
    pub fn pick(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: i18n::bare(key!("menu.open")),
            filters: vec![(
                t!("dialog.photos").to_string(),
                folder::KINDS.iter().map(|kind| (*kind).into()).collect(),
            )],
            ..Default::default()
        };
        tx.open_file(options, |s: &mut Self, picked, tx| {
            if let Ok(Some(path)) = picked {
                s.open(path, tx);
            }
        });
    }

    /// Hands the photo to the app at `app`, for what Photofix doesn't do: editing, saving,
    /// duplicating, renaming and reverting.
    pub fn open_with(&mut self, app: &Path, tx: &mut Tx) {
        if let Some(path) = self.current.clone()
            && tx.open_paths_with(app, [&path]).is_err()
        {
            self.tell_unavailable(app, tx);
        }
    }

    /// Selects the photo in a Finder window, where it can be renamed, moved or tagged.
    pub fn show_in_finder(&mut self, tx: &mut Tx) {
        if let Some(path) = self.current.clone()
            && tx.reveal_path(&path).is_err()
        {
            self.tell(t!("notice.finder_failed").into(), tx);
        }
    }

    /// Opens one of the apps that come with macOS.
    pub fn launch(&mut self, app: &str, tx: &mut Tx) {
        if tx.open_path(app).is_err() {
            self.tell_unavailable(Path::new(app), tx);
        }
    }

    fn tell_unavailable(&mut self, app: &Path, tx: &mut Tx) {
        let name = app.file_stem().unwrap_or_default().display().to_string();
        self.tell(t!("notice.app_unavailable", app = name), tx);
    }

    /// Moves the photo to the Trash, and shows the next one in its folder, or the one before
    /// if it was the last.
    pub fn trash(&mut self, tx: &mut Tx) {
        let Some(path) = self.current.clone() else {
            return;
        };
        let gone = path.clone();
        let asked = tx.trash_paths([&path], move |s: &mut Self, result, tx| {
            s.trashed(&gone, result, tx);
        });
        if let Err(why) = asked {
            self.trashed(&path, Err(why), tx);
        }
    }

    fn trashed(&mut self, path: &Path, result: Result<(), TrashError>, tx: &mut Tx) {
        if let Err(why) = result {
            let notice = t!("notice.trash_failed", name = title(path), reason = why);
            self.tell(notice, tx);
            return;
        }
        let next = if self.current.as_deref() == Some(path) {
            let after = self.neighbour(1).map(|p| (p.clone(), Arrival::Next));
            after.or_else(|| self.neighbour(-1).map(|p| (p.clone(), Arrival::Previous)))
        } else {
            self.current.clone().map(|p| (p, Arrival::InPlace))
        };
        if let Some(folder) = &mut self.folder {
            folder.photos.retain(|p| p != path);
        }
        self.recent.retain(|p| p != path);
        match next {
            Some((next, arrival)) => self.present(next, arrival, tx),
            None => {
                tx.set_title(crate::NAME);
                self.stop_slideshow(tx);
                self.show_nothing();
            }
        }
    }

    /// Asks where to write a copy of the photo, as a JPEG, HEIC, PNG or TIFF, or as a PDF, and
    /// has macOS's `sips` write it.
    pub fn export(&mut self, pdf: bool, tx: &mut Tx) {
        let Some(path) = self.current.clone() else {
            return;
        };
        let stem = path.file_stem().map_or_else(
            || t!("export.untitled").into(),
            |stem| stem.to_string_lossy(),
        );
        let (word, formats) = if pdf {
            (key!("menu.export_as_pdf"), &[sips::PDF][..])
        } else {
            (key!("menu.export"), &sips::PHOTO[..])
        };
        let options = FileDialogOptions {
            title: i18n::bare(word),
            directory: path.parent().map(Path::to_path_buf),
            file_name: Some(format!("{stem}.{}", formats[0].extensions[0])),
            filters: formats
                .iter()
                .map(|format| {
                    let exts = format.extensions.iter().map(|ext| (*ext).to_string());
                    (format.name.to_string(), exts.collect())
                })
                .collect(),
            ..Default::default()
        };
        tx.save_file(options, move |s: &mut Self, picked, _| {
            if let Ok(Some(to)) = picked {
                s.exporting += 1;
                s.work.spawn(move || {
                    let result = sips::export(&path, &to);
                    Done::Exported { to, result }
                });
            }
        });
    }

    pub(super) fn exported(&mut self, to: &Path, result: Result<(), Error>, tx: &mut Tx) -> bool {
        self.exporting = self.exporting.saturating_sub(1);
        match result {
            Ok(()) => {
                self.tell(t!("notice.exported", name = title(to)), tx);
                // A copy in this photo's folder is one more to step to.
                if let Some(current) = self.current.clone()
                    && current.parent() == to.parent()
                {
                    self.list(&current);
                }
            }
            Err(why) => {
                let notice = t!("notice.export_failed", name = title(to), reason = why);
                self.tell(notice, tx);
            }
        }
        true
    }

    /// Offers the photo to the share sheet: Mail, Messages, AirDrop, Notes and the rest.
    pub fn share(&mut self, tx: &mut Tx) {
        let Some(path) = self.current.clone() else {
            return;
        };
        // It points at the dock when there is one, which is where the eye is.
        let anchor = if self.dock_visible() {
            "dock"
        } else {
            "window"
        };
        tx.share(Share::new().file(path), anchor, |_: &mut Self, _, _| {});
    }

    /// Has Preview print the photo, with its Print dialog, as Finder's File > Print does.
    pub fn print(&mut self, tx: &mut Tx) {
        if let Some(path) = self.current.clone()
            && let Err(why) = appkit::print_with(Path::new(apps::PREVIEW), &path)
        {
            self.tell(why.to_string(), tx);
        }
    }

    /// Empties Open Recent.
    pub fn clear_recent(&mut self, _tx: &mut Tx) {
        appkit::clear_recent();
        self.recent.clear();
    }

    #[cfg(test)]
    pub fn recent(&self) -> &[std::path::PathBuf] {
        &self.recent
    }

    /// Puts `path` at the top of Open Recent, and tells macOS, which keeps the list for the
    /// app's bundle.
    pub(super) fn remember(&mut self, path: &Path) {
        appkit::note_recent(path);
        let kept = appkit::recent();
        if kept.is_empty() {
            self.recent.retain(|p| p != path);
            self.recent.insert(0, path.to_path_buf());
            self.recent.truncate(RECENT_MAX);
        } else {
            self.recent = kept;
        }
    }
}
