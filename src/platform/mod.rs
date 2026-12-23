//! What Photofix asks of macOS itself, where Rune doesn't offer it: AppKit's menus, recent
//! documents, Open With and printing (`appkit`), ImageIO's HEIC and thumbnails (`imageio`), and
//! `sips`'s exports (`sips`).
//!
//! `appkit` and `imageio` are the only code that calls macOS's own APIs, and so the only unsafe
//! code in Photofix.

pub mod appkit;
pub mod imageio;
pub mod sips;

/// The apps of macOS's that Photofix hands photos and jobs to.
pub mod apps {
    /// Prints for Photofix, and has its words for the menus.
    pub const PREVIEW: &str = "/System/Applications/Preview.app";
    /// Imports from cameras, iPhones and scanners.
    pub const IMAGE_CAPTURE: &str = "/System/Applications/Image Capture.app";
    /// The screenshot tool Shift-Command-5 brings up.
    pub const SCREENSHOT: &str = "/System/Applications/Utilities/Screenshot.app";
}

/// Photofix's icon, as macOS shows it where there's no bundle to read it from.
const ICON: &[u8] = include_bytes!("../../assets/icon.png");

/// Gives the Dock Photofix's icon when it runs outside its app bundle, as with `cargo run`,
/// where macOS would show the one it has for any program. In its bundle, macOS shows the bundle's
/// own icon, with its dark variant where it has one, and this leaves it be.
pub fn show_icon() {
    if in_bundle() {
        return;
    }
    if let Err(why) = rune::set_app_icon(ICON) {
        eprintln!("Photofix: the Dock icon couldn’t be set: {why}");
    }
}

/// Whether Photofix runs from an app bundle: `Photofix.app/Contents/MacOS/Photofix`.
fn in_bundle() -> bool {
    std::env::current_exe().is_ok_and(|exe| {
        exe.ancestors()
            .nth(3)
            .and_then(|bundle| bundle.extension())
            .is_some_and(|ext| ext == "app")
    })
}
