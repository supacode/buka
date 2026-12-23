//! File > Export: macOS's `sips` writes a copy of a photo as a JPEG, HEIC, PNG or TIFF, or as a
//! PDF.

use std::path::Path;
use std::process::Command;

use crate::error::Error;

/// A format Export writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    /// Its name in the Save panel.
    pub name: &'static str,
    /// The extensions it's saved with, the one the Save panel suggests first.
    pub extensions: &'static [&'static str],
    /// What `sips` calls it.
    sips: &'static str,
}

/// What File > Export offers, in the Save panel's order.
pub const PHOTO: [Format; 4] = [
    Format {
        name: "JPEG",
        extensions: &["jpg", "jpeg"],
        sips: "jpeg",
    },
    Format {
        name: "HEIC",
        extensions: &["heic", "heif"],
        sips: "heic",
    },
    Format {
        name: "PNG",
        extensions: &["png"],
        sips: "png",
    },
    Format {
        name: "TIFF",
        extensions: &["tiff", "tif"],
        sips: "tiff",
    },
];

/// What File > Export as PDF writes.
pub const PDF: Format = Format {
    name: "PDF",
    extensions: &["pdf"],
    sips: "pdf",
};

impl Format {
    /// The format `path`'s extension names, if Photofix writes it.
    fn of(path: &Path) -> Option<Format> {
        let ext = path.extension()?.to_str()?;
        PHOTO.into_iter().chain([PDF]).find(|format| {
            format
                .extensions
                .iter()
                .any(|e| ext.eq_ignore_ascii_case(e))
        })
    }
}

/// Writes the photo at `from` to `to`, in the format `to`'s extension names.
pub fn export(from: &Path, to: &Path) -> Result<(), Error> {
    let format = Format::of(to).ok_or(Error::ExportFormat)?;
    let out = Command::new("/usr/bin/sips")
        .args(["-s", "format", format.sips])
        .arg(from)
        .arg("--out")
        .arg(to)
        .output()?;
    if out.status.success() && to.exists() {
        return Ok(());
    }
    // `sips` says what went wrong last.
    let said = String::from_utf8_lossy(&out.stderr);
    let why = said.lines().map(str::trim).rfind(|line| !line.is_empty());
    Err(Error::Export(why.map(str::to_string)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_extension_names_its_format_whatever_its_case() {
        let of = |name: &str| Format::of(Path::new(name)).map(|f| f.name);
        assert_eq!(of("a.JPG"), Some("JPEG"));
        assert_eq!(of("a.heif"), Some("HEIC"));
        assert_eq!(of("a.tif"), Some("TIFF"));
        assert_eq!(of("a.pdf"), Some("PDF"));
        assert_eq!(of("a.doc"), None);
        assert_eq!(of("pdf"), None);
    }

    #[test]
    fn a_format_photofix_doesnt_write_is_refused() {
        let refused = export(Path::new("/nonexistent.png"), Path::new("/tmp/a.doc"));
        assert_eq!(refused, Err(Error::ExportFormat));
    }
}
