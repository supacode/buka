//! The words macOS has already. Each is read from the string table of the app or framework of
//! macOS's that has the same item, mostly Preview, whose File and View menus Picha's follow,
//! so it reads as the rest of the Mac does, in each of the languages macOS is translated into.
//! Where macOS has no such word, or doesn't speak the language, it's the catalog's.
//!
//! `locales/system.json` says where each word is kept:
//!
//! - `bundles`: macOS's apps and frameworks, by a short name;
//! - `words`: string tables, each with the catalog's keys it has a word for, and the word's key in
//!   the table (Preview's menu items are keyed by their place in its menus);
//! - `app_menu`: About, Hide and Quit, which macOS has only with an app's name in them; see
//!   [`AppItem`].

use std::collections::HashMap;
use std::sync::OnceLock;

use rune::Label;
use rune_i18n::Key;
use rune_json::Value;

use super::{I18N, catalog, language};
use crate::platform::appkit;

const SYSTEM_JSON: &str = include_str!("../../locales/system.json");

/// A string table of one of macOS's apps or frameworks, and the words Picha takes from it.
#[derive(Debug)]
struct Table {
    /// The app or framework's path.
    bundle: String,
    /// The table's name.
    table: String,
    /// The catalog's key for each word, and the word's key in the table.
    keys: Vec<(Key, String)>,
    /// For the app menu's items: the name of the app they're of, which they have in them.
    app: Option<String>,
    /// For the app menu's items: the app's name as they have it in the languages macOS
    /// translates it into, by language. Without `app`, the items are read in these only.
    names: Vec<(String, String)>,
}

impl Table {
    /// The name of the app the app menu's items are of, as they have it in `language`.
    fn app_in(&self, language: &str) -> Option<&str> {
        self.names
            .iter()
            .find(|(of, _)| of == language)
            .map(|(_, name)| name.as_str())
            .or(self.app.as_deref())
    }

    /// The word for the catalog's `key` in `language`, or `fallback` where macOS has none.
    fn lookup(&self, key: Key, fallback: &str, language: &str) -> Option<String> {
        let (_, id) = self.keys.iter().find(|(k, _)| *k == key)?;
        Some(appkit::localized(
            &self.bundle,
            &self.table,
            id,
            fallback,
            language,
        ))
    }
}

/// What `locales/system.json` says.
#[derive(Debug)]
struct Sources {
    words: Vec<Table>,
    app_menu: Vec<Table>,
}

impl Sources {
    fn get() -> &'static Sources {
        static SOURCES: OnceLock<Sources> = OnceLock::new();
        SOURCES.get_or_init(|| {
            Sources::parse(SYSTEM_JSON).unwrap_or_else(|why| {
                panic!("locales/system.json isn’t as Picha reads it: {why}")
            })
        })
    }

    fn parse(json: &str) -> Result<Sources, String> {
        let root = rune_json::parse_owned(json).map_err(|e| e.to_string())?;
        let bundles: HashMap<&str, &str> = entries(&root, "bundles")?
            .iter()
            .map(|(name, path)| Ok((name.as_str(), string(path, name)?)))
            .collect::<Result<_, String>>()?;
        let tables = |section: &str| -> Result<Vec<Table>, String> {
            list(&root, section)?
                .iter()
                .map(|table| {
                    let name = field(table, "bundle")?;
                    let bundle = bundles
                        .get(name)
                        .ok_or_else(|| format!("no bundle is called {name}"))?;
                    let keys = entries(table, "keys")?
                        .iter()
                        .map(|(key, id)| {
                            let found = catalog::CATALOG
                                .find_key(key)
                                .ok_or_else(|| format!("{key} isn’t in locales/app/en.json"))?;
                            Ok((found, string(id, key)?.to_string()))
                        })
                        .collect::<Result<_, String>>()?;
                    Ok(Table {
                        bundle: (*bundle).to_string(),
                        table: field(table, "table")?.to_string(),
                        keys,
                        app: table
                            .get("name")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        names: match table.get("names") {
                            None => Vec::new(),
                            Some(_) => entries(table, "names")?
                                .iter()
                                .map(|(language, name)| {
                                    Ok((language.clone(), string(name, language)?.to_string()))
                                })
                                .collect::<Result<_, String>>()?,
                        },
                    })
                })
                .collect()
        };
        Ok(Sources {
            words: tables("words")?,
            app_menu: tables("app_menu")?,
        })
    }
}

fn entries<'a>(value: &'a Value, name: &str) -> Result<&'a [(String, Value)], String> {
    value
        .get(name)
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{name} isn’t an object"))
}

fn list<'a>(value: &'a Value, name: &str) -> Result<&'a [Value], String> {
    value
        .get(name)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{name} isn’t a list"))
}

fn field<'a>(value: &'a Value, name: &str) -> Result<&'a str, String> {
    value
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{name} isn’t a string"))
}

fn string<'a>(value: &'a Value, name: &str) -> Result<&'a str, String> {
    value
        .as_str()
        .ok_or_else(|| format!("{name} isn’t a string"))
}

/// macOS's word for the catalog's `key`, in the language Picha runs in, if macOS keeps one.
pub(super) fn word(key: Key) -> Option<&'static str> {
    static WORDS: OnceLock<Vec<Option<String>>> = OnceLock::new();
    let words = WORDS.get_or_init(|| {
        let mut words = vec![None; catalog::KEYS.len()];
        for table in &Sources::get().words {
            for (key, _) in &table.keys {
                words[key.index()] = table.lookup(*key, I18N.text(*key), language());
            }
        }
        words
    });
    words.get(key.index())?.as_deref()
}

/// macOS's word for the catalog's `key` in `language`, an Apple localization such as `de` or
/// `en_GB`, if macOS keeps one.
#[cfg(test)]
fn word_in(key: Key, language: &str) -> Option<String> {
    let english = I18N.text(key);
    Sources::get()
        .words
        .iter()
        .find_map(|table| table.lookup(key, english, language))
}

/// The app menu's items that name the app.
#[derive(Clone, Copy, Debug)]
pub enum AppItem {
    About,
    Hide,
    Quit,
}

impl AppItem {
    fn key(self) -> Key {
        match self {
            AppItem::About => key!("menu.about"),
            AppItem::Hide => key!("menu.hide"),
            AppItem::Quit => key!("menu.quit"),
        }
    }

    /// The item for the app called `app`, in the language Picha runs in.
    pub fn text(self, app: &str) -> String {
        self.in_language(app, language())
    }

    /// The item for the app called `app`, in `language`.
    ///
    /// macOS has these only with an app's name in them, so they're read from one of its apps,
    /// with the name swapped for `app`; where an item doesn't have the name, from the next.
    /// Where the item puts an ending on the name, the app has to be one whose name takes the
    /// same ending as Picha's, so these come first, in their languages only: Image Capture in
    /// Turkish, "Görüntü Yakalama’yı Gizle", which ends in "a" as Picha does; and Contacts in
    /// Croatian and Hungarian, whose items leave the name as it is ("Više o aplikaciji
    /// Kontakti", "Kilépés a Kontaktok appból") where TextEdit's and QuickTime Player's don't.
    /// Elsewhere TextEdit's, and where TextEdit is translated, QuickTime Player's, which never is.
    pub fn in_language(self, app: &str, language: &str) -> String {
        let key = self.key();
        let english = I18N.text(key);
        for table in &Sources::get().app_menu {
            let Some(name) = table.app_in(language) else {
                continue;
            };
            let fallback = rune_i18n::render(english, &[("app", &name)]);
            if let Some(item) = table.lookup(key, &fallback, language)
                && item.contains(name)
            {
                return item.replacen(name, app, 1);
            }
        }
        rune_i18n::render(english, &[("app", &app)])
    }
}

/// Rune's own words on the menu bar (the app, Edit and Window menus, and the File and View
/// menus' names), for `rune::set_labels`.
pub fn label(label: Label<'_>) -> Option<String> {
    let key = match label {
        Label::About(app) => return Some(AppItem::About.text(app)),
        Label::Hide(app) => return Some(AppItem::Hide.text(app)),
        Label::Quit(app) => return Some(AppItem::Quit.text(app)),
        Label::Menu("File") => key!("menu.file"),
        Label::Menu("View") => key!("menu.view"),
        Label::Menu("Edit") => key!("menu.edit"),
        Label::Menu("Window") => key!("menu.window"),
        Label::Undo => key!("menu.undo"),
        Label::Redo => key!("menu.redo"),
        Label::Cut => key!("menu.cut"),
        Label::Copy => key!("menu.copy"),
        Label::Paste => key!("menu.paste"),
        Label::SelectAll => key!("menu.select_all"),
        Label::StartDictation => key!("menu.start_dictation"),
        Label::Minimize => key!("menu.minimize"),
        Label::Zoom => key!("menu.zoom"),
        Label::Close => key!("menu.close_window"),
        Label::BringAllToFront => key!("menu.bring_all_to_front"),
        Label::Services => key!("menu.services"),
        Label::HideOthers => key!("menu.hide_others"),
        Label::ShowAll => key!("menu.show_all"),
        _ => return None,
    };
    Some(super::text(key).to_string())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn system_json_is_read_whole() {
        let sources = Sources::get();
        let words: usize = sources.words.iter().map(|t| t.keys.len()).sum();
        assert_eq!(words, 43);
        assert_eq!(sources.app_menu.len(), 4);
        for table in sources.words.iter().chain(&sources.app_menu) {
            assert!(
                Path::new(&table.bundle).exists(),
                "{} is on this Mac",
                table.bundle
            );
        }
    }

    #[test]
    fn rune_takes_macos_words_for_its_own_items() {
        assert_eq!(label(Label::Menu("File")).as_deref(), Some("File"));
        assert_eq!(
            label(Label::Hide("Picha")).as_deref(),
            Some("Hide Picha")
        );
        assert_eq!(AppItem::Quit.text("Picha"), "Quit Picha");
    }

    #[test]
    fn the_words_are_macos_own_in_each_language() {
        let cases = [
            (key!("menu.file"), "de", "Ablage"),
            (key!("menu.open"), "de", "Öffnen …"),
            (key!("menu.open_recent"), "de", "Benutzte Dokumente"),
            (key!("menu.show_in_finder"), "de", "Im Finder anzeigen"),
            (key!("menu.print"), "ja", "プリント…"),
            (key!("menu.open_with"), "fr", "Ouvrir avec"),
            (key!("menu.move_to_trash"), "en_GB", "Move to Bin"),
            (key!("menu.minimize"), "en_GB", "Minimise"),
            (key!("menu.view"), "de", "Darstellung"),
            (key!("menu.zoom_to_fit"), "de", "Größe an Fenster anpassen"),
            (key!("menu.show_toolbar"), "de", "Symbolleiste einblenden"),
            (key!("menu.exit_full_screen"), "de", "Vollbildmodus aus"),
            (key!("menu.slideshow"), "ja", "スライドショー"),
        ];
        for (key, language, expected) in cases {
            assert_eq!(
                word_in(key, language).as_deref(),
                Some(expected),
                "{key:?} in {language}"
            );
        }
    }

    #[test]
    fn american_english_stays_american() {
        assert_eq!(
            word_in(key!("menu.move_to_trash"), "en").as_deref(),
            Some("Move to Trash")
        );
        assert_eq!(
            word_in(key!("menu.minimize"), "en").as_deref(),
            Some("Minimize")
        );
    }

    #[test]
    fn the_app_menu_names_picha_in_each_language() {
        let cases = [
            (AppItem::Quit, "de", "Picha beenden"),
            (AppItem::About, "fr", "À propos de Picha"),
            (AppItem::About, "tr", "Picha Hakkında"),
            (AppItem::Hide, "tr", "Picha’yı Gizle"),
            (AppItem::Quit, "tr", "Picha’dan Çık"),
            (AppItem::About, "hr", "Više o aplikaciji Picha"),
            (AppItem::Hide, "hr", "Sakrij Picha"),
            (AppItem::Quit, "hu", "Kilépés a Picha appból"),
            (AppItem::Quit, "uk", "Завершити Picha"),
            (AppItem::About, "ja", "Pichaについて"),
            (AppItem::Quit, "xx", "Quit Picha"),
        ];
        for (item, language, expected) in cases {
            assert_eq!(
                item.in_language("Picha", language),
                expected,
                "{item:?} in {language}"
            );
        }
    }

    #[test]
    fn every_word_is_found_in_german() {
        for table in &Sources::get().words {
            for (key, _) in &table.keys {
                assert_ne!(
                    word_in(*key, "de").as_deref(),
                    Some(I18N.text(*key)),
                    "{} has a German word",
                    catalog::KEYS[key.index()]
                );
            }
        }
    }
}
