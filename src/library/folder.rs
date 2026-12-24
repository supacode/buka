//! The photos beside the one open, in the order Finder lists them.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::io;
use std::iter::Peekable;
use std::path::{Path, PathBuf};
use std::str::Chars;

/// The photos Picha opens, by extension. macOS's ImageIO decodes cameras' (see `imageio`), and
/// Rune the rest, both off the UI thread.
pub const KINDS: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "heif"];

/// Whether Picha shows `path` among a folder's photos.
pub fn is_photo(path: &Path) -> bool {
    !name(path).starts_with('.') && has_extension(path, KINDS)
}

/// Whether `path` is a camera's photo, JPEG, HEIC or HEIF, which ImageIO decodes only as large
/// as it's shown.
pub fn is_cameras(path: &Path) -> bool {
    has_extension(path, &["jpg", "jpeg", "heic", "heif"])
}

fn has_extension(path: &Path, kinds: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| kinds.iter().any(|k| e.eq_ignore_ascii_case(k)))
}

fn name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// The photos in `dir`, in Finder's order. Hidden files, such as the `._` files macOS leaves on
/// other drives, aren't photos.
pub fn list(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut photos: Vec<(String, PathBuf)> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|t| !t.is_dir()))
        .map(|entry| entry.path())
        .filter(|path| is_photo(path))
        .map(|path| (name(&path), path))
        .collect();
    photos.sort_by(|(a, _), (b, _)| natural(a, b).then_with(|| a.cmp(b)));
    Ok(photos.into_iter().map(|(_, path)| path).collect())
}

/// The photos among `paths`, in their order, with the photos in each folder among them in its
/// place, in Finder's order. One given twice, or given with its folder, is there once. A folder
/// that can't be read has none, and files that aren't photos are left out.
pub fn gather(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut photos = Vec::new();
    for path in paths {
        if path.is_dir() {
            photos.extend(list(path).unwrap_or_default());
        } else if is_photo(path) {
            photos.push(path.clone());
        }
    }
    let mut seen = HashSet::new();
    photos.retain(|photo| seen.insert(photo.clone()));
    photos
}

/// Orders names much as Finder does: case aside, and runs of digits by their value, so `IMG_2`
/// comes before `IMG_10`.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        let order = match (a.peek(), b.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let (m, n) = (digits(&mut a), digits(&mut b));
                let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                m.len().cmp(&n.len()).then_with(|| m.cmp(n))
            }
            (Some(x), Some(y)) => {
                let order = x.to_lowercase().cmp(y.to_lowercase());
                a.next();
                b.next();
                order
            }
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

/// The run of ASCII digits at the front of `chars`.
fn digits(chars: &mut Peekable<Chars>) -> String {
    let mut run = String::new();
    while let Some(c) = chars.next_if(char::is_ascii_digit) {
        run.push(c);
    }
    run
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(names: &[&str]) -> Vec<String> {
        let mut names: Vec<String> = names.iter().map(|n| (*n).into()).collect();
        names.sort_by(|a, b| natural(a, b));
        names
    }

    #[test]
    fn numbers_go_by_value_and_letters_ignore_case() {
        assert_eq!(
            sorted(&[
                "IMG_10.jpg",
                "img_2.jpg",
                "IMG_1.jpg",
                "b.png",
                "A.png",
                "IMG_007.jpg"
            ]),
            [
                "A.png",
                "b.png",
                "IMG_1.jpg",
                "img_2.jpg",
                "IMG_007.jpg",
                "IMG_10.jpg"
            ]
        );
    }

    #[test]
    fn a_name_before_another_that_continues_it() {
        assert_eq!(natural("photo", "photo 2"), Ordering::Less);
        assert_eq!(natural("photo 2", "photo"), Ordering::Greater);
        assert_eq!(natural("Photo", "photo"), Ordering::Equal);
    }

    #[test]
    fn photos_are_known_by_extension_and_hidden_files_are_not_photos() {
        assert!(is_photo(Path::new("/a/IMG_1.HEIC")));
        assert!(is_photo(Path::new("/a/b.jpeg")));
        assert!(!is_photo(Path::new("/a/notes.txt")));
        assert!(!is_photo(Path::new("/a/._IMG_1.jpg")));
        assert!(!is_photo(Path::new("/a/jpg")));
        assert!(is_cameras(Path::new("x.heif")) && is_cameras(Path::new("x.JPG")));
        assert!(!is_cameras(Path::new("x.png")));
    }
}
