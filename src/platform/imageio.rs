//! What macOS's ImageIO does for Picha: decoding cameras' photos, and thumbnails.
//!
//! JPEG, HEIC and HEIF photos, as cameras and iPhones take them: ImageIO decodes them only as
//! large as they're shown, turned upright by their EXIF orientation. A JPEG it decodes at a half,
//! a quarter or an eighth of its size for little more than the cost of the pixels it keeps, so a
//! 36-megapixel photo fitted to the window decodes in a third of the time decoding it whole
//! takes; zoomed in, it's decoded again as large as the zoom needs (`app::browse`). Colours
//! wider than sRGB, as an iPhone's, stay Display P3. Rune can't read HEIC at all: it would need
//! a `libheif` macOS doesn't ship.
//!
//! Thumbnails, for the sidebar and the contact sheet: ImageIO makes them small from the start,
//! from the one a camera stored in the file where there is one, so a folder of large photos
//! doesn't have to be decoded whole.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

use rune_objc::{CFBoolean, CFData, CFDictionary, CFNumber, CFString, CFURL, CfRef};

use crate::error::Error;

/// The longest side a photo is decoded to, in pixels, however far it's zoomed: as much as Rune
/// draws.
pub const LONGEST: u32 = 8192;

/// `CGImageSource`, opaque.
#[repr(C)]
struct Source([u8; 0]);

/// `CGImageDestination`, opaque.
#[repr(C)]
struct Destination([u8; 0]);

/// `CGImage`, opaque.
#[repr(C)]
struct CgImage([u8; 0]);

/// `CGColorSpace`, opaque.
#[repr(C)]
struct ColorSpace([u8; 0]);

/// `CGContext`, opaque.
#[repr(C)]
struct Context([u8; 0]);

/// `CGRect`: its origin, then its size.
#[repr(C)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// `kCGImageAlphaPremultipliedLast`, the only RGBA with alpha a bitmap context draws: Rune
/// takes straight alpha, so pixels with any are unpremultiplied after.
const PREMULTIPLIED_LAST: u32 = 1;
/// `kCGImageAlphaNone`, `kCGImageAlphaNoneSkipLast` and `kCGImageAlphaNoneSkipFirst`: opaque.
const OPAQUE: [u32; 3] = [0, 5, 6];
/// `kCFNumberSInt64Type`.
const SINT64: isize = 4;
/// `kCFNumberFloat64Type`.
const FLOAT64: isize = 6;
/// The dots an inch an image is taken to have when it doesn't say: a point to each pixel.
const DPI: f64 = 72.0;

#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    static kCGImageSourceCreateThumbnailFromImageAlways: *const CFString;
    static kCGImageSourceCreateThumbnailWithTransform: *const CFString;
    static kCGImageSourceThumbnailMaxPixelSize: *const CFString;
    static kCGImagePropertyPixelWidth: *const CFString;
    static kCGImagePropertyPixelHeight: *const CFString;
    static kCGImagePropertyOrientation: *const CFString;
    static kCGImagePropertyDPIWidth: *const CFString;
    static kCGImagePropertyDPIHeight: *const CFString;

    fn CGImageSourceCreateWithData(
        data: *const CFData,
        options: *const CFDictionary,
    ) -> *const Source;
    fn CGImageSourceCreateWithURL(url: *const CFURL, options: *const CFDictionary)
    -> *const Source;
    fn CGImageSourceGetCount(source: *const Source) -> usize;
    fn CGImageSourceGetPrimaryImageIndex(source: *const Source) -> usize;
    fn CGImageSourceCopyPropertiesAtIndex(
        source: *const Source,
        index: usize,
        options: *const CFDictionary,
    ) -> *const CFDictionary;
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
    #[cfg(test)]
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

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: *const CFString;
    static kCGColorSpaceDisplayP3: *const CFString;

    fn CGImageGetWidth(image: *const CgImage) -> usize;
    fn CGImageGetHeight(image: *const CgImage) -> usize;
    fn CGImageGetAlphaInfo(image: *const CgImage) -> u32;
    fn CGImageGetColorSpace(image: *const CgImage) -> *const ColorSpace;
    fn CGColorSpaceIsWideGamutRGB(space: *const ColorSpace) -> bool;
    fn CGColorSpaceCreateWithName(name: *const CFString) -> *const ColorSpace;
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: *const ColorSpace,
        bitmap_info: u32,
    ) -> *const Context;
    fn CGContextDrawImage(context: *const Context, rect: Rect, image: *const CgImage);
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDataCreateMutable(allocator: *const c_void, capacity: isize) -> *const CFData;
    fn CFDictionaryGetValue(dictionary: *const CFDictionary, key: *const c_void) -> *const c_void;
    fn CFGetTypeID(object: *const c_void) -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFNumberGetValue(number: *const c_void, kind: isize, value: *mut c_void) -> bool;
}

/// A photo ImageIO decoded, turned upright.
pub struct Decoded {
    /// Straight-alpha RGBA8, rows top first, `width` by `height`.
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// Whether the colours are Display P3's, as a photo's with colours past sRGB's are kept;
    /// otherwise they're sRGB's.
    pub p3: bool,
    /// The photo's own size, upright, however small it was decoded.
    pub size: [u32; 2],
}

/// Decodes the photo in `bytes` upright, as large as fits inside `inside` pixels without
/// growing past its own size or `LONGEST`.
pub fn decode(bytes: &[u8], inside: [u32; 2]) -> Result<Decoded, Error> {
    let data = CFData::from_bytes(bytes);
    let (owned_source, index) = open(&data)?;
    let size = Properties::of(&owned_source, index)
        .and_then(|p| p.upright())
        .ok_or(Error::NoImage)?
        .0;
    let image = scaled(&owned_source, index, longest_inside(size, inside))?;
    let (rgba, width, height, p3) = pixels(&image)?;
    Ok(Decoded {
        rgba,
        width,
        height,
        p3,
        size,
    })
}

/// The longest side of `size` fitted inside `inside`, never larger than it is, nor `LONGEST`.
pub fn longest_inside(size: [u32; 2], inside: [u32; 2]) -> u32 {
    let scale = (f64::from(inside[0]) / f64::from(size[0].max(1)))
        .min(f64::from(inside[1]) / f64::from(size[1].max(1)))
        .min(1.0);
    let longest = f64::from(size[0].max(size[1]));
    // To the nearest whole pixel, and at least one.
    ((longest * scale).round() as u32).clamp(1, LONGEST)
}

/// How large the image at `path` is meant to be seen, in points, upright, as Preview opens it:
/// a point to a pixel at the 72 dots an inch cameras and most exports say, half a point at a
/// Retina screenshot's 144. Only as much of the file is read as says so.
pub fn natural_size(path: &Path) -> Option<[f32; 2]> {
    let url = CFURL::from_file_system_representation(path.as_os_str().as_bytes(), false)?;
    // SAFETY: `url` is a live CFURL, and no options are passed. The Create Rule makes the
    // result ours to release, which `CfRef` does.
    let owned_source =
        unsafe { CfRef::from_create_rule(CGImageSourceCreateWithURL(url.as_ptr(), ptr::null())) }?;
    let (owned_source, index) = primary(owned_source).ok()?;
    let properties = Properties::of(&owned_source, index)?;
    let ([width, height], turned) = properties.upright()?;
    // SAFETY: the keys are constants ImageIO exports, valid for the life of the process.
    let dpi = |key| {
        properties
            .float(key)
            .filter(|dpi| *dpi > 0.0)
            .unwrap_or(DPI)
    };
    let (across, down) = unsafe {
        (
            dpi(kCGImagePropertyDPIWidth),
            dpi(kCGImagePropertyDPIHeight),
        )
    };
    let (across, down) = if turned {
        (down, across)
    } else {
        (across, down)
    };
    Some([
        (f64::from(width) * DPI / across) as f32,
        (f64::from(height) * DPI / down) as f32,
    ])
}

/// The properties of an image in a source: its size, orientation and resolution among them.
struct Properties(CfRef<CFDictionary>);

impl Properties {
    fn of(owned_source: &CfRef<Source>, index: usize) -> Option<Self> {
        // SAFETY: the source is live and `index` came from it. The Create Rule makes the
        // dictionary ours to release, which `CfRef` does.
        unsafe {
            CfRef::from_create_rule(CGImageSourceCopyPropertiesAtIndex(
                owned_source.as_ptr(),
                index,
                ptr::null(),
            ))
        }
        .map(Properties)
    }

    /// The CFNumber at `key`, read as the CFNumber type `kind` into `out`, if it's there and is
    /// one that reads as that exactly.
    fn number(&self, key: *const CFString, kind: isize, out: *mut c_void) -> bool {
        // SAFETY: the dictionary is live, and the value it gives back lives as long as it does.
        let value = unsafe { CFDictionaryGetValue(self.0.as_ptr(), key.cast()) };
        // SAFETY: the value is a live CF object, so it has a type to ask about.
        if value.is_null() || unsafe { CFGetTypeID(value) != CFNumberGetTypeID() } {
            return false;
        }
        // SAFETY: `value` is a CFNumber, and `out` points to room for a `kind`.
        unsafe { CFNumberGetValue(value, kind, out) }
    }

    fn int(&self, key: *const CFString) -> Option<i64> {
        let mut out: i64 = 0;
        self.number(key, SINT64, (&raw mut out).cast())
            .then_some(out)
    }

    fn float(&self, key: *const CFString) -> Option<f64> {
        let mut out: f64 = 0.0;
        self.number(key, FLOAT64, (&raw mut out).cast())
            .then_some(out)
    }

    /// The image's size in pixels, upright, and whether it's turned a quarter to be: as its
    /// EXIF orientation says a phone held sideways took it, it's as tall as it's stored wide.
    fn upright(&self) -> Option<([u32; 2], bool)> {
        // SAFETY: the keys are constants ImageIO exports, valid for the life of the process.
        let (width, height, orientation) = unsafe {
            (
                self.int(kCGImagePropertyPixelWidth)?,
                self.int(kCGImagePropertyPixelHeight)?,
                self.int(kCGImagePropertyOrientation),
            )
        };
        let (width, height) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
        let turned = matches!(orientation, Some(5..=8));
        Some((
            if turned {
                [height, width]
            } else {
                [width, height]
            },
            turned,
        ))
    }
}

/// The image at `index`, upright and no more than `longest` pixels on its longer side: decoded
/// from the image itself, never from a thumbnail stored beside it.
fn scaled(
    owned_source: &CfRef<Source>,
    index: usize,
    longest: u32,
) -> Result<CfRef<CgImage>, Error> {
    // SAFETY: the keys are constants ImageIO exports, valid for the life of the process.
    let (always, upright, size) = unsafe {
        (
            kCGImageSourceCreateThumbnailFromImageAlways,
            kCGImageSourceCreateThumbnailWithTransform,
            kCGImageSourceThumbnailMaxPixelSize,
        )
    };
    let yes = CFBoolean::from_bool(true);
    let max = CFNumber::from_i32(i32::try_from(longest).unwrap_or(i32::MAX));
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
    unsafe {
        CfRef::from_create_rule(CGImageSourceCreateThumbnailAtIndex(
            owned_source.as_ptr(),
            index,
            options.as_ptr(),
        ))
    }
    .ok_or(Error::NoImage)
}

/// The pixels of `image`, as straight-alpha RGBA8 in Display P3 if its colours reach past
/// sRGB's and in sRGB otherwise, with its width and height and which of the two they're in.
fn pixels(image: &CfRef<CgImage>) -> Result<(Vec<u8>, u32, u32, bool), Error> {
    // SAFETY: the image is live.
    let (width, height) = unsafe {
        (
            CGImageGetWidth(image.as_ptr()),
            CGImageGetHeight(image.as_ptr()),
        )
    };
    // SAFETY: as above; the colour space is the image's, and lives as long as it does.
    let p3 = unsafe {
        let space = CGImageGetColorSpace(image.as_ptr());
        !space.is_null() && CGColorSpaceIsWideGamutRGB(space)
    };
    // SAFETY: the names are constants CoreGraphics exports, valid for the life of the process.
    let name = unsafe {
        if p3 {
            kCGColorSpaceDisplayP3
        } else {
            kCGColorSpaceSRGB
        }
    };
    // SAFETY: `name` names a colour space CoreGraphics has. The Create Rule makes it ours to
    // release, which `CfRef` does.
    let space = unsafe { CfRef::from_create_rule(CGColorSpaceCreateWithName(name)) }
        .ok_or(Error::OutOfMemory)?;
    let mut rgba = vec![0u8; width * height * 4];
    // SAFETY: `rgba` holds `height` rows of `width * 4` bytes and outlives the context, which
    // is dropped before it's handed on; the colour space is live. The Create Rule makes the
    // context ours to release, which `CfRef` does.
    let context = unsafe {
        CfRef::from_create_rule(CGBitmapContextCreate(
            rgba.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            space.as_ptr(),
            PREMULTIPLIED_LAST,
        ))
    }
    .ok_or(Error::OutOfMemory)?;
    let whole = Rect {
        x: 0.0,
        y: 0.0,
        width: width as f64,
        height: height as f64,
    };
    // SAFETY: the context and image are live; the image is drawn at its own size.
    unsafe { CGContextDrawImage(context.as_ptr(), whole, image.as_ptr()) };
    drop(context);
    // SAFETY: the image is live.
    if !OPAQUE.contains(&unsafe { CGImageGetAlphaInfo(image.as_ptr()) }) {
        unpremultiply(&mut rgba);
    }
    let (width, height) = (
        u32::try_from(width).map_err(|_| Error::OutOfMemory)?,
        u32::try_from(height).map_err(|_| Error::OutOfMemory)?,
    );
    Ok((rgba, width, height, p3))
}

/// Takes premultiplied RGBA8 back to straight alpha, as Rune takes it.
fn unpremultiply(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha != 0 && alpha != 255 {
            for c in &mut pixel[..3] {
                *c = ((u32::from(*c) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
}

/// A thumbnail of the photo at `path`, no more than `max` pixels on its longer side and turned
/// upright, as a JPEG.
pub fn thumbnail(path: &Path, max: u32) -> Result<Vec<u8>, Error> {
    let bytes = std::fs::read(path)?;
    let data = CFData::from_bytes(&bytes);
    let (owned_source, index) = open(&data)?;
    let image = scaled(&owned_source, index, max).map_err(|_| Error::NoThumbnail)?;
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
    primary(owned_source)
}

/// The source, and the index of its primary image, if it has an image at all.
fn primary(owned_source: CfRef<Source>) -> Result<(CfRef<Source>, usize), Error> {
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
#[cfg(test)]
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

/// The image in `bytes` written as a JPEG.
#[cfg(test)]
pub fn jpeg_for_test(bytes: &[u8]) -> Vec<u8> {
    transcode(bytes, "public.jpeg", &[]).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        rune::encode_png_rgba8(w, h, &[30, 140, 220, 255].repeat((w * h) as usize)).unwrap()
    }

    #[test]
    fn an_image_is_meant_to_be_seen_a_point_a_pixel_unless_it_says_otherwise() {
        let dir = std::env::temp_dir().join(format!("picha-natural-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, bytes: Vec<u8>| {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let plain = write("plain.png", png(400, 200));
        assert_eq!(
            natural_size(&plain),
            Some([400.0, 200.0]),
            "at 72 dots an inch"
        );
        // SAFETY: the keys are constants ImageIO exports, valid for the life of the process.
        let (across, down, orientation) = unsafe {
            (
                kCGImagePropertyDPIWidth,
                kCGImagePropertyDPIHeight,
                kCGImagePropertyOrientation,
            )
        };
        let retina = transcode(
            &png(400, 200),
            "public.png",
            &[
                (across, CFNumber::from_i32(144)),
                (down, CFNumber::from_i32(144)),
            ],
        )
        .unwrap();
        let retina = write("retina.png", retina);
        assert_eq!(
            natural_size(&retina),
            Some([200.0, 100.0]),
            "a Retina screenshot's 144"
        );
        let sideways = transcode(
            &png(400, 200),
            "public.heic",
            &[(orientation, CFNumber::from_i32(6))],
        )
        .unwrap();
        let sideways = write("sideways.heic", sideways);
        assert_eq!(natural_size(&sideways), Some([200.0, 400.0]), "upright");
        assert_eq!(natural_size(&dir.join("missing.png")), None);
        assert_eq!(
            natural_size(&write("note.txt", b"not a photo".to_vec())),
            None
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_photo_decodes_upright_and_only_as_large_as_asked() {
        // Stored 400 by 200, and turned a quarter by its EXIF orientation (6).
        let heic = heic_for_test(&png(400, 200), 6);
        let whole = decode(&heic, [u32::MAX, u32::MAX]).unwrap();
        assert_eq!((whole.width, whole.height), (200, 400), "upright");
        assert_eq!(whole.size, [200, 400]);
        assert_eq!(whole.rgba.len(), 200 * 400 * 4);
        let close = |a: u8, b: u8| a.abs_diff(b) <= 3;
        let px = &whole.rgba[..4];
        // HEIC is lossy, so the colour comes back near what it was.
        assert!(
            close(px[0], 30) && close(px[1], 140) && close(px[2], 220),
            "{px:?}"
        );
        assert_eq!(px[3], 255, "opaque");

        let fitted = decode(&heic, [100, 100]).unwrap();
        assert_eq!(
            (fitted.width, fitted.height),
            (50, 100),
            "inside 100 by 100"
        );
        assert_eq!(fitted.size, [200, 400], "the photo's own size, still");

        let small = decode(&png(40, 20), [1000, 1000]).unwrap();
        assert_eq!((small.width, small.height), (40, 20), "never grown");
    }

    #[test]
    fn see_through_pixels_come_back_straight() {
        let half = rune::encode_png_rgba8(2, 1, &[200, 100, 50, 128, 0, 0, 0, 0]).unwrap();
        let decoded = decode(&half, [10, 10]).unwrap();
        let px = &decoded.rgba[..4];
        assert_eq!(px[3], 128);
        assert!(
            px[0].abs_diff(200) <= 2 && px[1].abs_diff(100) <= 2,
            "{px:?}"
        );
    }

    #[test]
    fn the_longest_side_fits_inside() {
        assert_eq!(longest_inside([6000, 4000], [1500, 1500]), 1500);
        assert_eq!(
            longest_inside([6000, 4000], [3000, 1000]),
            1500,
            "the height binds"
        );
        assert_eq!(longest_inside([600, 400], [3000, 3000]), 600, "never grown");
        assert_eq!(longest_inside([20000, 100], [u32::MAX, u32::MAX]), LONGEST);
    }

    #[test]
    fn a_thumbnail_is_small_upright_and_a_jpeg() {
        let dir = std::env::temp_dir().join(format!("picha-thumb-{}", std::process::id()));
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
        assert!(matches!(
            decode(b"not a photo", [10, 10]),
            Err(Error::NoImage)
        ));
        assert!(decode(&[], [10, 10]).is_err());
    }
}
