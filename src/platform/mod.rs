//! What Picha asks of macOS itself, where Rune doesn't offer it: AppKit's menus, recent
//! documents, Open With, printing and the default photo viewer (`appkit`), ImageIO's HEIC and
//! thumbnails (`imageio`), and `sips`'s exports (`sips`).
//!
//! `appkit` and `imageio` are the only code that calls macOS's own APIs, and so the only unsafe
//! code in Picha.

use std::path::{Path, PathBuf};

pub mod appkit;
pub mod imageio;
pub mod sips;

/// The apps of macOS's that Picha hands photos and jobs to.
pub mod apps {
    /// Prints for Picha, and has its words for the menus.
    pub const PREVIEW: &str = "/System/Applications/Preview.app";
    /// Imports from cameras, iPhones and scanners.
    pub const IMAGE_CAPTURE: &str = "/System/Applications/Image Capture.app";
    /// The screenshot tool Shift-Command-5 brings up.
    pub const SCREENSHOT: &str = "/System/Applications/Utilities/Screenshot.app";
}

/// Picha's icon, as macOS shows it where there's no bundle to read it from.
const ICON: &[u8] = include_bytes!("../../assets/icon.png");

/// Gives the Dock Picha's icon when it runs outside its app bundle, as with `cargo run`,
/// where macOS would show the one it has for any program. In its bundle, macOS shows the bundle's
/// own icon, with its dark variant where it has one, and this leaves it be.
pub fn show_icon() {
    if in_bundle() {
        return;
    }
    if let Err(why) = rune::set_app_icon(ICON) {
        eprintln!("Picha: the Dock icon couldn’t be set: {why}");
    }
}

/// Whether Picha runs from an app bundle: `Picha.app/Contents/MacOS/Picha`.
fn in_bundle() -> bool {
    bundle().is_some()
}

/// The app bundle Picha runs from, if it runs from one.
fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bundle = exe.ancestors().nth(3)?;
    (bundle.extension()? == "app").then(|| bundle.to_path_buf())
}

/// The app bundle Picha runs from, if it's been put in Applications, where macOS can always
/// find it to open photos in. A downloaded app opened where it was unzipped runs from a hidden
/// copy that macOS makes, until it's moved there.
#[cfg(not(test))]
pub fn installed() -> Option<PathBuf> {
    bundle().filter(|bundle| in_applications(bundle, std::env::home_dir().as_deref()))
}

/// Whether `bundle` is in `/Applications` or the Applications folder in `home`.
fn in_applications(bundle: &Path, home: Option<&Path>) -> bool {
    bundle.starts_with("/Applications")
        || home.is_some_and(|home| bundle.starts_with(home.join("Applications")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_app_in_applications_counts_as_installed() {
        let home = Path::new("/Users/someone");
        for (bundle, installed) in [
            ("/Applications/Picha.app", true),
            ("/Applications/Photos/Picha.app", true),
            ("/Users/someone/Applications/Picha.app", true),
            ("/Users/someone/Downloads/Picha.app", false),
            (
                "/private/var/folders/x/T/AppTranslocation/1A2B/d/Picha.app",
                false,
            ),
            ("/Volumes/Picha/Picha.app", false),
        ] {
            assert_eq!(
                in_applications(Path::new(bundle), Some(home)),
                installed,
                "{bundle}"
            );
        }
    }
}
