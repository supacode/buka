# Picha

Picha is a minimal, native photo viewer for macOS, written in Rust with
[Rune](https://github.com/anomalyco/rune).

- Open a photo with File > Open… (⌘O) or Open Recent, by dropping it on the window or its Dock
  icon, from Finder's Open With, or by naming it on the command line. The window opens in the
  photo's shape, as large as it's meant to be seen, a point to a pixel at 72 dots an inch as
  Preview does, so far as the screen has room; stepping on keeps it that size. The photo's name
  is in the title bar above it.
- Step through the other photos in the same folder, in Finder's order, with the arrow keys or the
  frosted dock along the bottom of the window. The photos either side decode ahead, so each step
  shows at once.
- Drop a folder on the window to step through its photos from the first, or drop several photos
  and folders together to step through just those, in the order they came, with each folder's
  photos in its place. The thumbnails, contact sheet and slideshow show the same photos.
- Zoom with the dock's − and + buttons, ⌘− and ⌘+ (or ⌘=), a pinch, or Control and the scroll
  wheel; scroll or drag a zoomed photo to move it about. A double tap with two fingers shows the
  photo at its actual size, and another fits it again. While it's zoomed, a round button beside
  the dock fits it again too. Each photo opens fitted.
- See the folder as thumbnails down the side, or as a contact sheet, and play it as a slideshow.
- JPEG, PNG, GIF, WebP, BMP, and HEIC and HEIF as iPhones take them, decoded off the UI thread and
  turned upright by their EXIF orientation. macOS's ImageIO decodes cameras' photos, JPEG and
  HEIC, only as large as the window shows them, so a 36-megapixel JPEG opens in about 45 ms
  where decoding it whole took 270; zoomed in, or with the window made larger, it's decoded
  again as large as it's shown, up to every pixel, in place. Colours past sRGB, as an iPhone's,
  stay Display P3. ImageIO makes the thumbnails too (`src/platform/imageio.rs`); Rune decodes
  the rest, whole.
- Each photo is simply there in place of the one before, however it's reached: nothing slides,
  fades or morphs, in the slideshow either.
- Picha can be the app photos open in from Finder and other apps. It asks the once, the first
  time it runs from Applications while they open in another app; Make Picha the Default Photo
  Viewer, in the Picha menu under About, does it any time after (`src/app/viewer.rs`). Run from
  anywhere else, as from Downloads, it doesn't ask, and the item says to move it to Applications
  first: macOS can only open photos in an app it can find again.

## The File menu

It's laid out like Preview's, but Picha only views photos: the rest of the menu hands the photo
to macOS, or to the macOS app that does the job (`src/menu.rs`).

| Item | Handed to |
| --- | --- |
| Open Recent | macOS's recent documents, which also fill the Dock menu and Apple menu > Recent Items |
| Open With | the apps that open the photo, as Finder lists them: Preview for editing, saving, duplicating and reverting |
| Show in Finder | Finder, for renaming, moving and tagging |
| Move to Trash ⌘⌫ | the Trash; Picha then shows the next photo |
| Import from Camera…, Import from Scanner… | Image Capture |
| Take Screenshot | Screenshot (the ⇧⌘5 tool) |
| Export…, Export as PDF… | a Save panel, then `sips`, as JPEG, HEIC, PNG, TIFF or PDF |
| Share… | the share sheet: AirDrop, Mail, Messages and the rest |
| Print… ⌘P | Preview's Print dialog, as Finder's File > Print does |

Close Window (⌘W) is in the standard Window menu. Escape closes it too, fading it out, once
there's no slideshow, contact sheet or full screen to back out of first. Closing the window quits
Picha, so its Dock icon is only there while a photo is open (`src/app/view.rs`).

The standard Edit menu leaves out Emoji & Symbols (⌃⌘Space), which AppKit and Rune put in every
app's: Picha has nothing to type into (`src/platform/appkit.rs`).

## The View menu

Preview's View menu, as much of it as applies to a photo (`src/menu.rs`, `src/zoom.rs`,
`src/library/thumbs.rs`).

| Item | Does |
| --- | --- |
| Hide Sidebar ⌥⌘1, Thumbnails ⌥⌘2 | hides the sidebar, or shows the folder's photos down the left side; click one to show it |
| Contact Sheet ⌥⌘6 | shows the folder's photos in a grid in the photo's place; click one to show it, or press Escape |
| Actual Size ⌘0 | a point to a pixel |
| Zoom to Fit ⌘9 | the whole photo, as large as fits, as each photo opens |
| Zoom In ⌘+, Zoom Out ⌘− | about the middle, two steps doubling or halving the photo; the dock has both too |
| Hide Toolbar ⌥⌘T | hides the dock (Picha's toolbar), and Show Toolbar brings it back |
| Slideshow ⇧⌘F | full screen, each photo for four seconds, round again after the last, until Escape |
| Enter Full Screen ⌃⌘F | full screen, and Exit Full Screen back, as Escape does |
| Float on Top | keeps the window above other apps' windows, and remembers it for the next photo opened |

The thumbnails are made by ImageIO, which uses the small copy a camera stores in the file where
there is one, a few at a time on threads of their own and those nearest the photo on screen first.

Preview's other View items are left out: tabs (Picha has one window); Table of Contents,
Highlights and Notes, Bookmarks, and the page layouts, which are for PDFs; Soft Proof with Profile
and Show Image Background, for print and transparent images; and Zoom to Selection, Show Markup
Toolbar and Customize Toolbar, which need a selection, markup and a toolbar Picha doesn't have.

## Symbols and words

Each item has a symbol beside it, as macOS 26's own menus do, but for Hide Toolbar, which has
none in Preview either. AppKit gives the standard items theirs; Rune has no way to give an item
one, so Picha puts its own on as a menu opens. Open Recent and Open With show each file's and
app's icon.

### In the Mac's language

The whole menu bar reads in the language macOS runs Picha in (System Settings > General >
Language & Region, where Picha can also be given a language of its own). Its words aren't
Picha's: each is macOS's, read from the app or framework that has the same item, mostly
Preview, so they match the rest of the Mac in each of the 40 or so languages it's translated
into. `locales/system.json` lists where each word is found, and `src/i18n/system.rs` reads them.
About, Hide and Quit Picha come from macOS's own apps, with the name swapped: mostly TextEdit
and QuickTime Player, whose names it doesn't translate. Where a language puts an ending on the
name, the app is one whose name takes the same ending as Picha's, or whose item leaves the name
as it is: Image Capture in Turkish ("Picha’yı Gizle"), Contacts in Croatian and Hungarian. Where
macOS has no word, or doesn't speak the language, the word comes from Picha's own catalog.

### Picha's own words

Everything else Picha says — the empty window, the dock's labels, notices and errors — is in
`locales/app/en.json`, one key to each message, with `{{name}}`-style placeholders. Code names a
message by its key, `t!("dock.next")` or `t!("dock.position", at = 3, count = 12)`; `build.rs`
compiles the catalogs into the program, so a key the catalog doesn't have fails the build.

For now the catalog is English only. To add a language, add it to `locales/locales.json`:

```json
{ "id": "de", "tag": "de", "label": "Deutsch" }
```

then translate `locales/app/en.json` into `locales/app/de.json`. A message left out falls back to
English, and `cargo test` checks that each catalog has only English's keys and placeholders.

## The code

| Where | What |
| --- | --- |
| `src/app/` | the app's state and what it does: browsing a folder (`browse.rs`), the File menu's jobs (`file.rs`), being the app photos open in (`viewer.rs`), sidebar, zoom and slideshow (`view.rs`), and the threads that decode, list and export (`work.rs`) |
| `src/ui/` | what's drawn: the stage and its slides (`stage.rs`), the dock, the sidebar and contact sheet |
| `src/menu.rs`, `src/zoom.rs` | the menu bar, and zooming and panning |
| `src/library/` | the photos browsed, from a folder in Finder's order or dropped together, and their thumbnails |
| `src/i18n/` | the words: the catalog, and macOS's own for the menus |
| `src/platform/` | the only code that calls macOS: AppKit (Open With's apps, printing, the recent list, the menu symbols, the app photos open in), ImageIO and `sips` |
| `src/error.rs` | what can go wrong, each said in the catalog's words |
| `src/tests/` | the app driven headless: opening, browsing, the File and View menus |

## Running

```bash
cargo run                      # an empty window
cargo run -- ~/Pictures/a.jpg  # open a photo
cargo test
```

A debug build can also render offscreen, which is handy for checking the UI:

```bash
cargo run -- photo.jpg --snap out.png --settle
```

## Building the app

```bash
scripts/mac-app.sh               # builds dist/Picha.app, for this Mac's chip
scripts/mac-app.sh --universal   # for Apple silicon and Intel Macs both
open dist/Picha.app
```

The app runs from wherever it sits; there's nothing to install. It tells macOS it views photos,
so it's in Finder's Open With menu, but it never takes over as the default app for them unasked.
Built here, it's signed for this Mac only and isn't notarized, so it's not for sharing: a release is.

The icon is drawn in `assets/Picha.icon` (light and dark SVGs), with `assets/icon.png` as the
version older macOS shows. The dark Dock icon on macOS 26 needs Xcode's `actool` to compile; without
it the app gets the light icon everywhere. Run outside the bundle, as `cargo run` does, Picha
puts `assets/icon.png` in the Dock itself. The script re-registers the bundle with LaunchServices,
so Finder and the Dock don't keep showing an earlier build's icon.

The bundle's `Info.plist` is `assets/Info.plist`; the script fills in the version from
`Cargo.toml`.

## Releasing

`.github/workflows/release.yml` builds the app for sharing. Set the version in `Cargo.toml`,
commit and push it, then either publish a release for it on GitHub's Releases page, with a new
tag `v0.2.0`, or push the tag yourself:

```bash
git tag v0.2.0
git push origin v0.2.0
```

On a Mac in GitHub Actions, with Xcode for the dark icon, it builds the app for Apple silicon and
Intel Macs, signs it with a Developer ID, has Apple notarize it, and attaches
`Picha-0.2.0-mac.zip` to the tag's release, beside the source code GitHub attaches to every
release. It takes a few minutes after the release is published. A pushed tag with no release gets
a draft one; look it over, then publish it. A tag that doesn't match `Cargo.toml`'s version fails.

From the Actions tab, Run workflow builds again: given a tag, it attaches the app to that tag's
release, replacing the one there, as when the build after publishing failed; without one, it just
builds the branch, and keeps the zip with the run. If a run fails with "The job was not acquired
by Runner", GitHub had no Apple silicon Mac free: run it again with `macos-26-intel` as the Mac
to build on.

Signing and notarizing need a membership of the Apple Developer Program, and these repository
secrets (Settings > Secrets and variables > Actions):

| Secret | What |
| --- | --- |
| `MACOS_CERTIFICATE` | a Developer ID Application certificate with its private key, exported from Keychain Access as a `.p12`, then base64'd: `base64 -i Certificates.p12 \| pbcopy` |
| `MACOS_CERTIFICATE_PASSWORD` | the password the `.p12` was exported with |
| `NOTARY_KEY` | an App Store Connect API key (Users and Access > Integrations), the `.p8` file's text |
| `NOTARY_KEY_ID` | that key's ID |
| `NOTARY_ISSUER_ID` | the issuer ID shown above the keys |

Without them it still builds, signed ad hoc, and warns that macOS will block the app when it's
downloaded, until it's allowed in System Settings > Privacy & Security.
