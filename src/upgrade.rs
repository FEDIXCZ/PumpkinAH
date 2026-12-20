//! Keeps settings files current after a plugin update: settings that a newer version added are
//! written into the existing file with their default values, and nothing the admin set changes.

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

/// When `text` lacks settings that `T` knows, the file with them added (at the end of each
/// section, with their defaults) and their dotted names. `None` when nothing is missing or the
/// file does not parse, in which case it is left as it is.
///
/// `T` must fill missing fields from its defaults (`#[serde(default)]`). The file is parsed into
/// `T` and serialized again, so every key it gains comes from the admin's own values plus the
/// defaults; entries the admin removed from a map stay removed. Values the admin wrote are kept
/// exactly, even ones the plugin fixes when it loads them.
pub fn fill_missing<T: DeserializeOwned + Serialize>(text: &str) -> Option<(String, Vec<String>)> {
    let mut file: Value = serde_json::from_str(text).ok()?;
    let parsed: T = serde_json::from_value(file.clone()).ok()?;
    let full = serde_json::to_value(parsed).ok()?;
    let mut added = Vec::new();
    merge(&mut file, &full, "", &mut added);
    if added.is_empty() {
        return None;
    }
    let mut out = serde_json::to_string_pretty(&file).ok()?;
    out.push('\n');
    Some((out, added))
}

/// Adds the keys of the flat string table `bundled` that `text` lacks. For language files.
pub fn fill_missing_table(text: &str, bundled: &str) -> Option<(String, Vec<String>)> {
    let mut file: Value = serde_json::from_str(text).ok()?;
    let full: Map<String, Value> = serde_json::from_str(bundled).ok()?;
    let obj = file.as_object_mut()?;
    let have: Vec<String> = obj.keys().map(|k| k.to_lowercase()).collect();
    let mut added = Vec::new();
    for (k, v) in full {
        if !have.contains(&k.to_lowercase()) {
            obj.insert(k.clone(), v);
            added.push(k);
        }
    }
    if added.is_empty() {
        return None;
    }
    let mut out = serde_json::to_string_pretty(&file).ok()?;
    out.push('\n');
    Some((out, added))
}

fn merge(file: &mut Value, full: &Value, path: &str, added: &mut Vec<String>) {
    match (file, full) {
        (Value::Object(f), Value::Object(d)) => {
            for (k, dv) in d {
                let name = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                match f.get_mut(k) {
                    Some(fv) => merge(fv, dv, &name, added),
                    // An unset optional value serializes as null; leaving it out means the same.
                    None if !dv.is_null() => {
                        f.insert(k.clone(), dv.clone());
                        added.push(name);
                    }
                    None => {}
                }
            }
        }
        (Value::Array(f), Value::Array(d)) if f.len() == d.len() => {
            for (i, (fv, dv)) in f.iter_mut().zip(d).enumerate() {
                merge(fv, dv, &format!("{path}[{i}]"), added);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Config, gui_config::GuiConfig};

    #[test]
    fn current_files_stay_untouched() {
        assert!(fill_missing::<Config>(&Config::default().to_pretty()).is_none());
        assert!(fill_missing::<GuiConfig>(&GuiConfig::default().to_pretty()).is_none());
    }

    #[test]
    fn new_settings_are_added_and_old_values_kept() {
        let mut v: Value = serde_json::from_str(&Config::default().to_pretty()).unwrap();
        let o = v.as_object_mut().unwrap();
        o.remove("update_check");
        o.insert("sales_tax_percent".into(), 12.into());
        // Removed map entries stay removed; out-of-range values are kept as written.
        o.insert(
            "listing_limits".into(),
            serde_json::json!({"PumpkinAH:limit.vip": 3}),
        );
        o.insert("min_price".into(), (-5).into());
        let (text, added) = fill_missing::<Config>(&v.to_string()).unwrap();
        assert_eq!(added, vec!["update_check".to_string()]);
        let after: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(after["update_check"], Value::Bool(true));
        assert_eq!(after["sales_tax_percent"], 12);
        assert_eq!(after["min_price"], -5);
        assert_eq!(
            after["listing_limits"],
            serde_json::json!({"PumpkinAH:limit.vip": 3})
        );
        // The new key goes at the end, the rest keeps its order.
        let keys: Vec<_> = after.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys.last().unwrap(), "update_check");
        assert_eq!(keys.first().unwrap(), "economy");
        assert!(fill_missing::<Config>(&text).is_none());
    }

    #[test]
    fn nested_gui_settings_are_added() {
        let mut v: Value = serde_json::from_str(&GuiConfig::default().to_pretty()).unwrap();
        v["main"].as_object_mut().unwrap().remove("rows");
        let (text, added) = fill_missing::<GuiConfig>(&v.to_string()).unwrap();
        assert_eq!(added, vec!["main.rows".to_string()]);
        let (g, _) = GuiConfig::parse(&text).unwrap();
        assert_eq!(g, GuiConfig::default());
    }

    #[test]
    fn broken_or_unknown_files_are_left_alone() {
        assert!(fill_missing::<Config>("{ not json").is_none());
        assert!(fill_missing::<Config>(r#"{"sales_tax": 1}"#).is_none());
    }

    #[test]
    fn language_tables_get_new_keys() {
        let bundled = r#"{"a": "A", "b": "B", "c": "C"}"#;
        let (text, added) = fill_missing_table(r#"{"b": "mine", "A": "x"}"#, bundled).unwrap();
        assert_eq!(added, vec!["c".to_string()]);
        let after: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(after["b"], "mine");
        assert_eq!(after["c"], "C");
        assert!(fill_missing_table(&text, bundled).is_none());
    }
}
