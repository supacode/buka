//! Every word Photofix shows, in the language macOS runs it in.
//!
//! The words are kept out of the code, in `locales/`:
//!
//! - `locales/app/<locale>.json`, one catalog for each language: the window's own words, its
//!   notices, and the English for every menu item. `build.rs` compiles them in. The code names
//!   each message by its key, with [`t!`] or [`key!`], and a key `en.json` lacks fails the build;
//!   a message a language lacks falls back to English. A language is added by adding its file
//!   and listing it in `locales/locales.json`.
//! - `locales/system.json`: where macOS keeps the words it has already, mostly in Preview's
//!   menus (see [`system`]). Those come in each of the 40 or so languages macOS is translated
//!   into, and win over the catalogs', so the menu bar reads as the rest of the Mac does.

/// The key of the message `name` in `locales/app/en.json`, checked as the code compiles.
macro_rules! key {
    ($name:literal) => {
        const { $crate::i18n::catalog_key($name) }
    };
}

/// The message `name` in the language Photofix runs in, as a `&'static str`; or, given
/// arguments, as a `String` with its `{{placeholders}}` filled:
/// `t!("notice.exported", name = file)`.
macro_rules! t {
    ($name:literal) => {
        $crate::i18n::text($crate::i18n::key!($name))
    };
    ($name:literal, $($arg:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::format(
            $crate::i18n::key!($name),
            &[$((stringify!($arg), &$value as &dyn ::std::fmt::Display)),+],
        )
    };
}

pub(crate) use {key, t};

mod system;

use std::fmt::Display;
use std::sync::OnceLock;

use rune_i18n::{I18n, Key};

pub use system::label;

use crate::platform::appkit;

/// The catalogs `build.rs` compiles from `locales/`: `KEYS`, each message's key, and `CATALOG`.
#[allow(dead_code, reason = "Photofix has no plural messages yet")]
mod catalog {
    include!(concat!(env!("OUT_DIR"), "/i18n.rs"));
}

static I18N: I18n = I18n::new(&catalog::CATALOG);

/// The key called `name`. In a `const`, as [`key!`] puts it, a name the catalog lacks fails the
/// build.
pub const fn catalog_key(name: &str) -> Key {
    Key::named(catalog::KEYS, name)
}

/// The message `key` names, in the language Photofix runs in: macOS's own word where it has
/// one, else the catalog's.
pub fn text(key: Key) -> &'static str {
    system::word(key).unwrap_or_else(|| I18N.text(key))
}

/// The message `key` names with each `{{name}}` in it filled from `args`.
pub fn format(key: Key, args: &[(&str, &dyn Display)]) -> String {
    rune_i18n::render(text(key), args)
}

/// The message without its ellipsis, as a dialog's title: Export… is the Export dialog's.
pub fn bare(key: Key) -> String {
    text(key).trim_end_matches('…').trim_end().to_string()
}

/// The language Photofix runs in, as an Apple localization (`de`, `en_GB`): the first of the
/// user's languages that macOS's menus are translated into, which macOS chooses, as it does for
/// its own apps.
pub fn language() -> &'static str {
    static LANGUAGE: OnceLock<String> = OnceLock::new();
    LANGUAGE.get_or_init(appkit::language)
}

/// The language as a BCP 47 tag (`en-GB`), as Rune and the catalogs take it.
pub fn locale() -> String {
    language().replace('_', "-")
}

/// Has the catalogs, and Rune's own items on the menu bar, speak the language Photofix runs in.
pub fn init() {
    let locale = locale();
    I18N.set_locale(I18N.negotiate([locale.as_str()]));
    rune::set_labels(label);
    rune::labels::set_locale(&locale);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_run_in_english() {
        assert_eq!(language(), "en");
        assert_eq!(t!("empty.title"), "No Photo Open");
        assert_eq!(t!("menu.open"), "Open…");
        assert_eq!(bare(key!("menu.export")), "Export");
    }

    #[test]
    fn placeholders_are_filled_by_name() {
        assert_eq!(t!("dock.position", at = 2, count = 10), "2 of 10");
        assert_eq!(
            t!("notice.export_failed", name = "a.jpg", reason = "disk full"),
            "Couldn’t export “a.jpg”: disk full"
        );
    }

    #[test]
    fn every_catalog_has_only_the_source_catalogs_keys_and_placeholders() {
        let source = catalog_messages("en");
        for locale in I18N.locales() {
            for (key, message) in catalog_messages(locale.id()) {
                let english = source
                    .iter()
                    .find(|(k, _)| *k == key)
                    .unwrap_or_else(|| panic!("{key} in {} is in en.json", locale.id()));
                assert_eq!(
                    placeholders(&message),
                    placeholders(&english.1),
                    "{key} in {} fills what English does",
                    locale.id()
                );
            }
        }
    }

    /// The messages in `locales/app/<id>.json`.
    fn catalog_messages(id: &str) -> Vec<(String, String)> {
        let path = format!("{}/locales/app/{id}.json", env!("CARGO_MANIFEST_DIR"));
        let json = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        rune_json::parse_owned(&json)
            .unwrap_or_else(|e| panic!("{path}: {e}"))
            .into_object()
            .unwrap_or_else(|| panic!("{path} is an object"))
            .into_iter()
            .map(|(key, value)| (key, value.into_string().expect("each message is a string")))
            .collect()
    }

    fn placeholders(message: &str) -> Vec<&str> {
        let mut names: Vec<&str> = rune_i18n::parts(message)
            .filter_map(|part| match part {
                rune_i18n::Part::Arg(name) => Some(name),
                rune_i18n::Part::Text(_) => None,
            })
            .collect();
        names.sort_unstable();
        names
    }
}
