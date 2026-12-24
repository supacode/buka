//! The app as a person uses it: clicks, keys, dialogs and dropped files against a window with no
//! screen, decoding real photos. Each file tries one part of it:
//!
//! - `opening`: opening photos, and those that won't open;
//! - `dropping`: a folder, or photos and folders together, dropped to browse by themselves;
//! - `browsing`: stepping through a folder, each photo there at once;
//! - `file_menu`: the File menu's hand-offs to macOS;
//! - `default_viewer`: asking to be the app photos open in, once, and the app menu's item;
//! - `view_menu`: zoom, the sidebar, the contact sheet, the dock and the slideshow.

mod browsing;
mod default_viewer;
mod dropping;
mod file_menu;
mod opening;
mod view_menu;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rune::{Env, GesturePhase, Key, KeyEvent, MagnifyEvent, MenuItem, Mods, Runtime, Shell};

use crate::app::{App, Decode};
use crate::zoom::Zoom;

/// The headless window's size, all of it the stage while there's no sidebar.
const STAGE: [f32; 2] = [960.0, 680.0];

struct Window {
    rt: Runtime<App>,
}

impl Window {
    fn open(first: Option<PathBuf>) -> Self {
        let rt = crate::build(first).headless_runtime((STAGE[0], STAGE[1]), Env::new(false, 2.0));
        let mut w = Self { rt };
        w.settle();
        w
    }

    /// Runs frames until the folder is listed and the photo has decoded, or failed to.
    fn settle(&mut self) {
        let start = Instant::now();
        self.rt.frame(1.0 / 60.0);
        while !self.rt.state.settled() {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "the photo decodes"
            );
            std::thread::sleep(Duration::from_millis(5));
            self.rt.frame(1.0 / 60.0);
        }
        self.rt.frame(1.0 / 60.0);
    }

    /// Runs frames until the photos either side of the one on screen have decoded too, so a step
    /// shows the next one at once.
    fn settle_ahead(&mut self) {
        let start = Instant::now();
        while !self.rt.state.decoded_ahead() {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "the photos either side decode"
            );
            std::thread::sleep(Duration::from_millis(5));
            self.rt.frame(1.0 / 60.0);
        }
        self.rt.frame(1.0 / 60.0);
    }

    fn press(&mut self, key: Key) {
        self.rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        self.settle();
    }

    /// Presses Escape, which Picha always takes, and says what it asked of the window: to
    /// close, or nothing.
    fn escape(&mut self) -> Option<Shell> {
        let ev = KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        };
        let (mut took, mut asked) = (false, None);
        self.rt.update(|s, tx| {
            took = s.key(&ev, tx);
            asked = tx.requested().shell();
        });
        assert!(took, "Picha takes Escape");
        self.settle();
        asked
    }

    /// Whether the window asks to close by `seconds` from now, as Picha would find then.
    fn closes_by(&mut self, seconds: f64) -> bool {
        let mut asked = None;
        self.rt.update(|s, tx| {
            s.poll(tx.clock() + seconds, tx);
            asked = tx.requested().shell();
        });
        asked == Some(Shell::Close)
    }

    fn click(&mut self, key: &str) {
        self.rt.click(key);
        self.settle();
    }

    fn drop_on(&mut self, file: PathBuf) {
        self.drop_all(vec![file]);
    }

    /// Drops `paths` together on the window, as a selection dragged from Finder.
    fn drop_all(&mut self, paths: Vec<PathBuf>) {
        let at = self.rt.find("window");
        self.rt.drop_files(paths, at);
        self.settle();
    }

    fn shows(&self, key: &str) -> bool {
        self.rt.find(key).is_some()
    }

    /// The file name of the photo on screen.
    fn showing(&self) -> Option<String> {
        Some(crate::app::title(self.rt.state.current()?))
    }

    /// The photo on screen's own size in pixels, once decoded.
    fn size(&self) -> Option<[u32; 2]> {
        let [w, h] = self.rt.state.photo_size()?;
        Some([w as u32, h as u32])
    }

    /// How many of the camera's photo on screen's pixels were decoded.
    fn decoded(&self) -> Option<[u32; 2]> {
        match self.rt.state.decode()? {
            Decode::Photo(photo) => Some(photo.decoded),
            _ => None,
        }
    }

    /// The File and View menus as they stand for the window now.
    fn menu(&self) -> Vec<MenuItem<App>> {
        crate::menu::items(&self.rt.state.menu_shape()).0
    }

    /// The menus' item `id`, in a submenu or not.
    fn item(&self, id: &str) -> MenuItem<App> {
        fn find(items: &[MenuItem<App>], id: &str) -> Option<MenuItem<App>> {
            items.iter().find_map(|item| {
                if item.item_id() == id {
                    Some(item.clone())
                } else {
                    find(item.children()?, id)
                }
            })
        }
        find(&self.menu(), id).unwrap_or_else(|| panic!("the menus have {id}"))
    }

    fn enabled(&self, id: &str) -> bool {
        self.item(id).is_enabled()
    }

    fn checked(&self, id: &str) -> bool {
        self.item(id).is_checked()
    }

    /// Picks the menus' item `id`, which has to be enabled.
    fn choose(&mut self, id: &str) {
        let item = self.item(id);
        let mut ran = false;
        self.rt.update(|s, tx| ran = item.invoke(s, tx));
        assert!(ran, "{id} is enabled");
        self.settle();
    }

    /// Lets `seconds` go by on the window's clock.
    fn wait(&mut self, seconds: f64) {
        self.rt.frame(seconds);
        self.settle();
    }

    fn zoom(&self) -> Zoom {
        self.rt.state.zoom()
    }

    /// Points to a pixel of the photo on screen, `photo` pixels, on the whole window.
    fn scale(&self, photo: [f32; 2]) -> f32 {
        self.zoom().scale(STAGE, photo)
    }

    fn pinch(&mut self, by: f32, at: (f32, f32)) {
        for (delta, phase) in [
            (0.0, GesturePhase::Began),
            (by, GesturePhase::Moved),
            (0.0, GesturePhase::Ended),
        ] {
            self.rt
                .magnify_event(MagnifyEvent::new(delta).at(at.0, at.1).phase(phase));
            self.rt.frame(1.0 / 60.0);
        }
        self.settle();
    }

    fn notice(&self) -> Option<String> {
        self.rt.state.notice().map(str::to_string)
    }

    /// Which photo of how many in its folder, counting from 1, as the dock says.
    fn place(&self) -> Option<(usize, usize)> {
        self.rt.state.position().map(|(at, of)| (at + 1, of))
    }
}

/// A folder of the test's own in the system's temporary folder, removed when it drops.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("picha-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// A `w` by `h` PNG of one colour.
    fn photo(&self, name: &str, w: u32, h: u32) -> PathBuf {
        self.file(name, &png(w, h))
    }

    /// A `w` by `h` JPEG, as a camera writes one.
    fn jpeg(&self, name: &str, w: u32, h: u32) -> PathBuf {
        self.file(name, &crate::platform::imageio::jpeg_for_test(&png(w, h)))
    }

    /// A `w` by `h` HEIC, as an iPhone writes one, turned by EXIF `orientation`.
    fn heic(&self, name: &str, w: u32, h: u32, orientation: i32) -> PathBuf {
        self.file(
            name,
            &crate::platform::imageio::heic_for_test(&png(w, h), orientation),
        )
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let rgba = [200, 120, 40, 255].repeat((w * h) as usize);
    rune::encode_png_rgba8(w, h, &rgba).unwrap()
}

fn names(paths: Vec<&Path>) -> Vec<String> {
    let mut names: Vec<String> = paths.into_iter().map(crate::app::title).collect();
    names.sort();
    names
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}
