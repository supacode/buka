//! What can go wrong, as Picha says it: each in the language it runs in, from the catalogs.

use std::fmt;
use std::io;

use crate::i18n::t;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The file couldn't be read, for the reason macOS gave.
    Io(String),
    /// A photo was asked for before the window was up to decode it.
    NotReady,
    /// ImageIO doesn't read the file as an image.
    NotAPhoto,
    /// The file is an image file, but holds no image.
    NoImage,
    /// ImageIO read the photo but couldn't make a thumbnail of it.
    NoThumbnail,
    /// ImageIO can't write images of the kind asked for.
    UnwritableKind,
    /// ImageIO couldn't rewrite the photo.
    Unconverted,
    OutOfMemory,
    /// Export was asked for a format Picha doesn't write.
    ExportFormat,
    /// `sips` didn't write the copy: its last words, where it had any.
    Export(Option<String>),
    /// A path macOS can't take, as it isn't UTF-8.
    UnfollowablePath,
    /// macOS didn't make Picha the app photos open in: why, where it said.
    NotDefault(Option<String>),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Io(why) | Error::Export(Some(why)) | Error::NotDefault(Some(why)) => why,
            Error::NotReady => t!("error.not_ready"),
            Error::NotAPhoto => t!("error.not_a_photo"),
            Error::NoImage => t!("error.no_image"),
            Error::NoThumbnail => t!("error.no_thumbnail"),
            Error::UnwritableKind => t!("error.unwritable_kind"),
            Error::Unconverted => t!("error.unconverted"),
            Error::OutOfMemory => t!("error.out_of_memory"),
            Error::ExportFormat => t!("error.export_formats"),
            Error::Export(None) => t!("error.export_unwritten"),
            Error::UnfollowablePath => t!("error.unfollowable_path"),
            Error::NotDefault(None) => t!("error.not_default"),
        })
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Io(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_is_said_in_the_catalogs_words() {
        let said = [
            (Error::NotReady, "Picha isn’t ready yet."),
            (Error::NotAPhoto, "This isn’t a photo macOS can read."),
            (Error::NoImage, "This file holds no image."),
            (
                Error::NoThumbnail,
                "macOS couldn’t make a thumbnail of this photo.",
            ),
            (
                Error::UnwritableKind,
                "macOS can’t write this kind of image.",
            ),
            (Error::Unconverted, "macOS couldn’t read this photo."),
            (Error::OutOfMemory, "Out of memory."),
            (
                Error::ExportFormat,
                "Picha exports JPEG, HEIC, PNG, TIFF and PDF.",
            ),
            (Error::Export(None), "macOS couldn’t write it."),
            (
                Error::UnfollowablePath,
                "macOS can’t follow this file’s path.",
            ),
            (Error::NotDefault(None), "macOS didn’t say why."),
        ];
        for (error, words) in said {
            assert_eq!(error.to_string(), words, "{error:?}");
        }
    }

    #[test]
    fn what_macos_said_is_passed_on_as_it_said_it() {
        assert_eq!(
            Error::Export(Some("disk full".into())).to_string(),
            "disk full"
        );
        let missing = io::Error::from(io::ErrorKind::NotFound);
        assert_eq!(Error::from(missing).to_string(), "entity not found");
    }
}
