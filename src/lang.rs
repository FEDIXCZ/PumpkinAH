//! Messages in the player's client language, from `lang/<locale>.json` in the data folder.
//!
//! English and Czech are built in and written to the folder on first start. A file may hold only
//! some keys; anything missing falls back to the default language and then to built-in English.

use std::{collections::BTreeMap, fs, path::Path};

pub const LANG_DIR: &str = "lang";

pub const BUNDLED: [(&str, &str); 2] = [
    ("en_us", include_str!("../assets/lang/en_us.json")),
    ("cs_cz", include_str!("../assets/lang/cs_cz.json")),
];

type Table = BTreeMap<String, String>;

#[derive(Debug, Clone, Default)]
pub struct Lang {
    tables: BTreeMap<String, Table>,
    default: String,
    english: Table,
}

/// `en-US`, `EN_us` and `en_us` are the same locale.
pub fn normalize_locale(locale: &str) -> String {
    locale.trim().to_lowercase().replace('-', "_")
}

fn parse_table(text: &str) -> Result<Table, String> {
    let map: BTreeMap<String, String> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    Ok(map
        .into_iter()
        .map(|(k, v)| (k.to_lowercase(), v))
        .collect())
}

impl Lang {
    /// Only the built-in languages.
    pub fn bundled(default: &str) -> Self {
        let mut tables = BTreeMap::new();
        for (name, text) in BUNDLED {
            tables.insert(name.to_string(), parse_table(text).unwrap_or_default());
        }
        let english = tables.get("en_us").cloned().unwrap_or_default();
        Self {
            tables,
            default: normalize_locale(default),
            english,
        }
    }

    /// Built-in languages overlaid with every `lang/*.json` in `dir`. Returns warnings for files
    /// that could not be read; those keep their built-in text.
    pub fn load(dir: &Path, default: &str) -> (Self, Vec<String>) {
        let mut lang = Self::bundled(default);
        let mut warnings = Vec::new();
        let folder = dir.join(LANG_DIR);
        let Ok(entries) = fs::read_dir(&folder) else {
            return (lang, warnings);
        };
        let mut files: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        files.sort();
        for path in files {
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let name = normalize_locale(stem);
            match fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|t| parse_table(&t))
            {
                Ok(table) => {
                    lang.tables.entry(name).or_default().extend(table);
                }
                Err(e) => warnings.push(format!("{}: {e}", path.display())),
            }
        }
        (lang, warnings)
    }

    /// Writes the built-in files that do not exist yet. In existing ones only texts added by a
    /// newer version are appended; texts already there are never changed. Returns what was added.
    pub fn write_missing(dir: &Path) -> std::io::Result<Vec<String>> {
        let folder = dir.join(LANG_DIR);
        fs::create_dir_all(&folder)?;
        let mut notes = Vec::new();
        for (name, text) in BUNDLED {
            let path = folder.join(format!("{name}.json"));
            match fs::read_to_string(&path) {
                Ok(current) => {
                    if let Some((full, added)) = crate::upgrade::fill_missing_table(&current, text)
                    {
                        fs::write(&path, full)?;
                        notes.push(format!(
                            "Added new texts to {LANG_DIR}/{name}.json: {}",
                            added.join(", ")
                        ));
                    }
                }
                Err(_) => fs::write(path, text)?,
            }
        }
        Ok(notes)
    }

    /// The text for `key` in `locale`: exact locale, then the same language (`cs` for `cs_cz`),
    /// then the default language, then English, then the key itself.
    pub fn get(&self, locale: &str, key: &str) -> String {
        let key = key.to_lowercase();
        let locale = normalize_locale(locale);
        let lang_only = locale.split('_').next().unwrap_or("").to_string();
        let same_language = self
            .tables
            .iter()
            .find(|(name, _)| name.split('_').next() == Some(lang_only.as_str()))
            .map(|(n, _)| n.clone());
        let order = [Some(locale), same_language, Some(self.default.clone())];
        for name in order.into_iter().flatten() {
            if let Some(v) = self.tables.get(&name).and_then(|t| t.get(&key)) {
                return v.clone();
            }
        }
        self.english.get(&key).cloned().unwrap_or(key)
    }

    /// `get` with `{name}` placeholders filled in.
    pub fn fmt(&self, locale: &str, key: &str, args: &[(&str, String)]) -> String {
        fill(&self.get(locale, key), args)
    }

    /// Replaces `{t:key}` with the text for `key`, then fills the placeholders.
    pub fn render(&self, locale: &str, template: &str, args: &[(&str, String)]) -> String {
        let mut out = String::with_capacity(template.len());
        let mut rest = template;
        while let Some(start) = rest.find("{t:") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 3..];
            match after.find('}') {
                Some(end) => {
                    out.push_str(&self.get(locale, &after[..end]));
                    rest = &after[end + 1..];
                }
                None => {
                    out.push_str(&rest[start..]);
                    rest = "";
                }
            }
        }
        out.push_str(rest);
        fill(&out, args)
    }

    /// A duration such as `1d 4h` or `35m`.
    pub fn duration(&self, locale: &str, secs: u64) -> String {
        let d = secs / 86_400;
        let h = (secs % 86_400) / 3600;
        let m = (secs % 3600) / 60;
        let part = |key: &str, n: u64| self.fmt(locale, key, &[("n", n.to_string())]);
        if d > 0 {
            if h > 0 {
                format!("{} {}", part("time.days", d), part("time.hours", h))
            } else {
                part("time.days", d)
            }
        } else if h > 0 {
            if m > 0 {
                format!("{} {}", part("time.hours", h), part("time.minutes", m))
            } else {
                part("time.hours", h)
            }
        } else if m > 0 {
            part("time.minutes", m)
        } else {
            self.get(locale, "time.under_minute")
        }
    }
}

/// Replaces `{name}` with its value. Unknown placeholders stay as they are.
pub fn fill(template: &str, args: &[(&str, String)]) -> String {
    let mut out = template.to_string();
    for (k, v) in args {
        let needle = format!("{{{k}}}");
        if out.contains(&needle) {
            out = out.replace(&needle, v);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_files_have_the_same_keys() {
        let en = parse_table(BUNDLED[0].1).unwrap();
        let cs = parse_table(BUNDLED[1].1).unwrap();
        let a: Vec<_> = en.keys().collect();
        let b: Vec<_> = cs.keys().collect();
        assert_eq!(a, b);
    }

    #[test]
    fn falls_back() {
        let l = Lang::bundled("en_us");
        assert_eq!(l.get("cs_cz", "gui.back"), "&eZpět");
        assert_eq!(l.get("cs-CZ", "gui.back"), "&eZpět");
        assert_eq!(l.get("cs_sk", "gui.back"), "&eZpět", "same language");
        assert_eq!(l.get("de_de", "gui.back"), "&eBack");
        assert_eq!(l.get("de_de", "no.such.key"), "no.such.key");
        let l = Lang::bundled("cs_cz");
        assert_eq!(l.get("de_de", "gui.back"), "&eZpět", "server default first");
    }

    #[test]
    fn renders_keys_and_placeholders() {
        let l = Lang::bundled("en_us");
        let s = l.render(
            "en_us",
            "{t:gui.price}: {price} {t:unclosed",
            &[("price", "5".into())],
        );
        assert_eq!(s, "Price: 5 {t:unclosed");
        assert_eq!(fill("{a}{b}{a}", &[("a", "1".into())]), "1{b}1");
    }

    #[test]
    fn durations() {
        let l = Lang::bundled("en_us");
        assert_eq!(l.duration("en_us", 30), "<1m");
        assert_eq!(l.duration("en_us", 125), "2m");
        assert_eq!(l.duration("en_us", 3 * 3600 + 60), "3h 1m");
        assert_eq!(l.duration("en_us", 2 * 86_400 + 4 * 3600 + 5), "2d 4h");
        assert_eq!(l.duration("en_us", 86_400), "1d");
    }

    #[test]
    fn bundled_files_get_new_texts() {
        let dir = std::env::temp_dir().join(format!("pumpkinah-lang-new-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert!(Lang::write_missing(&dir).unwrap().is_empty());
        let path = dir.join(LANG_DIR).join("cs_cz.json");
        fs::write(&path, r#"{"gui.back": "Zpátky"}"#).unwrap();
        let notes = Lang::write_missing(&dir).unwrap();
        assert_eq!(notes.len(), 1, "{notes:?}");
        let table = parse_table(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(table["gui.back"], "Zpátky");
        assert_eq!(table.len(), parse_table(BUNDLED[1].1).unwrap().len());
        assert!(Lang::write_missing(&dir).unwrap().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn files_overlay_builtin() {
        let dir = std::env::temp_dir().join(format!("pumpkinah-lang-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Lang::write_missing(&dir).unwrap();
        fs::write(
            dir.join(LANG_DIR).join("cs_cz.json"),
            r#"{"gui.back": "Zpátky"}"#,
        )
        .unwrap();
        fs::write(
            dir.join(LANG_DIR).join("de_DE.json"),
            r#"{"gui.back": "Zurück"}"#,
        )
        .unwrap();
        fs::write(dir.join(LANG_DIR).join("broken.json"), "{").unwrap();
        let (l, w) = Lang::load(&dir, "en_us");
        assert_eq!(w.len(), 1);
        assert_eq!(l.get("cs_cz", "gui.back"), "Zpátky");
        assert_eq!(
            l.get("cs_cz", "gui.price"),
            "Cena",
            "other keys keep built-in text"
        );
        assert_eq!(l.get("de_de", "gui.back"), "Zurück");
        Lang::write_missing(&dir).unwrap();
        assert!(
            fs::read_to_string(dir.join(LANG_DIR).join("cs_cz.json"))
                .unwrap()
                .contains("Zpátky")
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
