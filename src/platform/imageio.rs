//! What macOS's ImageIO does for Photofix: HEIC photos, and thumbnails.
//!
//! HEIC and HEIF photos, as iPhones take them: Rune decodes these only through a `libheif` that
//! macOS doesn't ship, but ImageIO reads them. So each is rewritten here as a JPEG, metadata and
//! all, which Rune then decodes as it does any other photo: the EXIF orientation turns it upright
//! and the colour profile carries over.
//!
//! Thumbnails, for the sidebar and the contact sheet: ImageIO makes them small from the start,
//! from the one a camera stored in the file where there is one, so a folder of large photos
//! doesn't have to be decoded whole.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::path::Path;
use std::ptr;

use rune_objc::{CFBoolean, CFData, CFDictionary, CFNumber, CFString, CfRef};

use crate::error::Error;

/// The rewrite's JPEG quality: past where any difference shows on screen.
const QUALITY: f64 = 0.95;

/// `CGImageSource`, opaque.
#[repr(C)]
struct Source([u8; 0]);

/// `CGImageDestination`, opaque.
#[repr(C)]
struct Destination([u8; 0]);

/// `CGImage`, opaque.
#[repr(C)]
struct CgImage([u8; 0]);

#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    static kCGImageDestinationLossyCompressionQuality: *const CFString;
    static kCGImageSourceCreateThumbnailFromImageAlways: *const CFString;
    static kCGImageSourceCreateThumbnailWithTransform: *const CFString;
    static kCGImageSourceThumbnailMaxPixelSize: *const CFString;
    #[cfg(test)]
    static kCGImagePropertyOrientation: *const CFString;

    fn CGImageSourceCreateWithData(
        data: *const CFData,
        options: *const CFDictionary,
    ) -> *const Source;
    fn CGImageSourceGetCount(source: *const Source) -> usize;
    fn CGImageSourceGetPrimaryImageIndex(source: *const Source) -> usize;
    fn CGImageSourceCreateThumbnailAtIndex(
        source: *const Source,
        index: usize,
        options: *const CFDictionary,
    ) -> *const CgImage;
    fn CGImageDestinationCreateWithData(
        data: *const CFData,
        kind: *const CFString,
        count: usize,
        options: *const CFDictionary,
    ) -> *const Destination;
    fn CGImageDestinationAddImageFromSource(
        destination: *const Destination,
        source: *const Source,
        index: usize,
        properties: *const CFDictionary,
    );
    fn CGImageDestinationAddImage(
        destination: *const Destination,
        image: *const CgImage,
        properties: *const CFDictionary,
    );
    fn CGImageDestinationFinalize(destination: *const Destination) -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDataCreateMutable(allocator: *const c_void, capacity: isize) -> *const CFData;
}

/// The photo in `heic` as a JPEG.
pub fn to_jpeg(heic: &[u8]) -> Result<Vec<u8>, Error> {
    // SAFETY: the key is a constant ImageIO exports, valid for the life of the process.
    let quality = unsafe { kCGImageDestinationLossyCompressionQuality };
    transcode(
        heic,
        "public.jpeg",
        &[(quality, CFNumber::from_f64(QUALITY))],
    )
}

/// A thumbnail of the photo at `path`, no more than `max` pixels on its longer side and turned
/// upright, as a JPEG.
pub fn thumbnail(path: &Path, max: u32) -> Result<Vec<u8>, Error> {
    let bytes = std::fs::read(path)?;
    let data = CFData::from_bytes(&bytes);
    let (owned_source, index) = open(&data)?;
    // SAFETY: the keys are constants ImageIO exports, valid for the life of the process.
    let (always, upright, size) = unsafe {
        (
            kCGImageSourceCreateThumbnailFromImageAlways,
            kCGImageSourceCreateThumbnailWithTransform,
            kCGImageSourceThumbnailMaxPixelSize,
        )
    };
    let yes = CFBoolean::from_bool(true);
    let max = CFNumber::from_i32(i32::try_from(max).unwrap_or(i32::MAX));
    let keys: [*const c_void; 3] = [always.cast(), upright.cast(), size.cast()];
    let values: [*const c_void; 3] = [
        yes.as_ptr().cast(),
        yes.as_ptr().cast(),
        max.as_ptr().cast(),
    ];
    // SAFETY: every key is an ImageIO constant CFString and every value a live CF object.
    let options = unsafe { CFDictionary::from_pairs(&keys, &values) };
    // SAFETY: the source and options are live, and `index` came from this source. The Create
    // Rule makes the image ours to release, which `CfRef` does.
    let image = unsafe {
        CfRef::from_create_rule(CGImageSourceCreateThumbnailAtIndex(
            owned_source.as_ptr(),
            index,
            options.as_ptr(),
        ))
    }
    .ok_or(Error::NoThumbnail)?;
    // SAFETY: an empty dictionary of no properties.
    let none = unsafe { CFDictionary::from_pairs(&[], &[]) };
    write("public.jpeg", |destination| {
        // SAFETY: the destination, image and properties are live.
        unsafe { CGImageDestinationAddImage(destination, image.as_ptr(), none.as_ptr()) }
    })
}

/// A source for the image in `data`, and the index of its primary image.
fn open(data: &CfRef<CFData>) -> Result<(CfRef<Source>, usize), Error> {
    // SAFETY: `data` is a live CFData, and no options are passed. The Create Rule makes the
    // result ours to release, which `CfRef` does.
    let owned_source =
        unsafe { CfRef::from_create_rule(CGImageSourceCreateWithData(data.as_ptr(), ptr::null())) }
            .ok_or(Error::NotAPhoto)?;
    // SAFETY: the source is live.
    if unsafe { CGImageSourceGetCount(owned_source.as_ptr()) } == 0 {
        return Err(Error::NoImage);
    }
    // SAFETY: as above.
    let index = unsafe { CGImageSourceGetPrimaryImageIndex(owned_source.as_ptr()) };
    Ok((owned_source, index))
}

/// An image of the type `kind` names, holding what `add` adds to the destination it's given.
fn write(kind: &str, add: impl FnOnce(*const Destination)) -> Result<Vec<u8>, Error> {
    // SAFETY: a null allocator is the default one, and 0 means no limit on capacity.
    let out = unsafe { CfRef::from_create_rule(CFDataCreateMutable(ptr::null(), 0)) }
        .ok_or(Error::OutOfMemory)?;
    let kind = CFString::from_str(kind);
    // SAFETY: `out` is a mutable CFData, as ImageIO writes into, and `kind` is a live CFString.
    let owned_destination = unsafe {
        CfRef::from_create_rule(CGImageDestinationCreateWithData(
            out.as_ptr(),
            kind.as_ptr(),
            1,
            ptr::null(),
        ))
    }
    .ok_or(Error::UnwritableKind)?;
    add(owned_destination.as_ptr());
    // SAFETY: the destination is live, and has had its one image added.
    if !unsafe { CGImageDestinationFinalize(owned_destination.as_ptr()) } {
        return Err(Error::Unconverted);
    }
    Ok(out.to_vec())
}

/// The primary image in `bytes`, in any format ImageIO reads, written as the type `kind` names
/// with `properties` over those it had.
fn transcode(
    bytes: &[u8],
    kind: &str,
    properties: &[(*const CFString, CfRef<CFNumber>)],
) -> Result<Vec<u8>, Error> {
    let data = CFData::from_bytes(bytes);
    let (owned_source, index) = open(&data)?;
    let keys: Vec<*const c_void> = properties.iter().map(|(k, _)| k.cast()).collect();
    let values: Vec<*const c_void> = properties.iter().map(|(_, v)| v.as_ptr().cast()).collect();
    // SAFETY: every key is an ImageIO constant CFString and every value a live CFNumber.
    let properties = unsafe { CFDictionary::from_pairs(&keys, &values) };
    write(kind, |destination| {
        // SAFETY: all four are live, and `index` came from this source.
        unsafe {
            CGImageDestinationAddImageFromSource(
                destination,
                owned_source.as_ptr(),
                index,
                properties.as_ptr(),
            );
        }
    })
}

/// The image in `bytes` written as a HEIC, turned by EXIF `orientation` (1 to 8).
#[cfg(test)]
pub fn heic_for_test(bytes: &[u8], orientation: i32) -> Vec<u8> {
    // SAFETY: the key is a constant ImageIO exports, valid for the life of the process.
    let key = unsafe { kCGImagePropertyOrientation };
    transcode(
        bytes,
        "public.heic",
        &[(key, CFNumber::from_i32(orientation))],
    )
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        rune::encode_png_rgba8(w, h, &[30, 140, 220, 255].repeat((w * h) as usize)).unwrap()
    }

    #[test]
    fn a_heic_becomes_a_jpeg() {
        let jpeg = to_jpeg(&heic_for_test(&png(64, 48), 1)).unwrap();
        assert_eq!(&jpeg[..3], &[0xFF, 0xD8, 0xFF], "it starts as a JPEG does");
    }

    #[test]
    fn a_thumbnail_is_small_upright_and_a_jpeg() {
        let dir = std::env::temp_dir().join(format!("photofix-thumb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Stored 400 by 200, and turned a quarter by its EXIF orientation (6).
        let path = dir.join("turned.heic");
        std::fs::write(&path, heic_for_test(&png(400, 200), 6)).unwrap();
        let jpeg = thumbnail(&path, 100).unwrap();
        assert_eq!(&jpeg[..3], &[0xFF, 0xD8, 0xFF], "it starts as a JPEG does");
        let image = rune::ImageCache::new(std::sync::Arc::new(|| {})).load(jpeg);
        assert_eq!(image.wait().ok(), Some([50, 100]), "upright, 100 at most");
        assert!(thumbnail(&dir.join("missing.jpg"), 100).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_isnt_an_image_is_refused() {
        // ImageIO opens any bytes, and finds no image in these.
        assert_eq!(to_jpeg(b"not a photo"), Err(Error::NoImage));
        assert!(to_jpeg(&[]).is_err());
    }
}
