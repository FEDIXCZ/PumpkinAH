//! The plugin's shared state: settings, languages, the store and open windows.
//!
//! Callbacks can overlap whenever one of them awaits, so the state sits behind one mutex that is
//! only ever held for synchronous work. Nothing may await while holding it.

use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    config::{CONFIG_FILE, Config},
    economy::Currency,
    gui::Session,
    gui_config::{GUI_FILE, GuiConfig},
    jsonc,
    lang::Lang,
    store::Store,
    upgrade,
};

/// Inside WASI the plugin data folder is preopened at the guest path `data`; the host path from
/// `get_data_folder()` cannot be opened by the guest.
pub const DATA_DIR: &str = "data";

pub struct State {
    pub cfg: Config,
    pub gui: GuiConfig,
    pub lang: Lang,
    pub store: Store,
    /// Open auction windows by player id.
    pub sessions: HashMap<String, Session>,
    /// The economy found last, if any.
    pub currency: Option<Currency>,
    /// Repeating expiry task.
    pub expiry_task: Option<u32>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn lock() -> MutexGuard<'static, Option<State>> {
    STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Runs `f` with the state. Returns `None` before load and after unload.
pub fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    lock().as_mut().map(f)
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Reads a settings file, writing the default when it is missing. A file that cannot be parsed
/// is an error so the caller can keep what it had. Settings added by a newer version are
/// written into an existing file with their defaults, and a file without explanations gets
/// them; the admin's values stay.
fn load_settings<T: serde::Serialize + serde::de::DeserializeOwned>(
    name: &str,
    parse: impl Fn(&str) -> Result<(T, Vec<String>), String>,
    default: impl Fn() -> String,
    encode: fn(&serde_json::Value) -> String,
) -> Result<(T, Vec<String>), String> {
    let path = Path::new(DATA_DIR).join(name);
    match fs::read_to_string(&path) {
        Ok(text) => {
            let parsed = parse(&text).map_err(|e| format!("{name}: {e}"))?;
            if let Some((value, added)) = upgrade::complete::<T>(&text)
                && (!added.is_empty() || !jsonc::has_comments(&text))
            {
                match fs::write(&path, encode(&value)) {
                    Ok(()) if added.is_empty() => {
                        tracing::info!("[PumpkinAH] Added explanations to {name}");
                    }
                    Ok(()) => tracing::info!(
                        "[PumpkinAH] Added new settings to {name}: {}",
                        added.join(", ")
                    ),
                    Err(e) => tracing::warn!("[PumpkinAH] Could not update {name}: {e}"),
                }
            }
            Ok(parsed)
        }
        Err(_) => {
            let text = default();
            if let Err(e) = fs::write(&path, &text) {
                tracing::warn!("[PumpkinAH] Could not write default {name}: {e}");
            }
            parse(&text).map_err(|e| format!("{name}: {e}"))
        }
    }
}

/// Settings read from disk, ready to swap in.
pub struct Settings {
    pub cfg: Config,
    pub gui: GuiConfig,
    pub lang: Lang,
    pub warnings: Vec<String>,
}

pub fn read_settings() -> Result<Settings, String> {
    let (cfg, mut warnings) = load_settings(
        CONFIG_FILE,
        Config::parse,
        || Config::default().to_pretty(),
        crate::config::encode,
    )?;
    let (gui, w) = load_settings(
        GUI_FILE,
        GuiConfig::parse,
        || GuiConfig::default().to_pretty(),
        crate::gui_config::encode,
    )?;
    warnings.extend(w.into_iter().map(|w| format!("{GUI_FILE}: {w}")));
    match Lang::write_missing(Path::new(DATA_DIR)) {
        Ok(notes) => {
            for n in notes {
                tracing::info!("[PumpkinAH] {n}");
            }
        }
        Err(e) => warnings.push(format!("could not write language files: {e}")),
    }
    let (lang, w) = Lang::load(Path::new(DATA_DIR), &cfg.default_language);
    warnings.extend(w);
    Ok(Settings {
        cfg,
        gui,
        lang,
        warnings,
    })
}

/// First load. Bad settings files fall back to the defaults so the plugin still starts.
pub fn init() {
    let settings = read_settings().unwrap_or_else(|e| {
        tracing::error!(
            "[PumpkinAH] {e}. Using default settings until it is fixed and /ah reload is run."
        );
        Settings {
            cfg: Config::default(),
            gui: GuiConfig::default(),
            lang: Lang::bundled("en_us"),
            warnings: Vec::new(),
        }
    });
    for w in &settings.warnings {
        tracing::warn!("[PumpkinAH] {w}");
    }
    let (store, warning) = Store::load(Path::new(DATA_DIR), now());
    if let Some(w) = warning {
        tracing::warn!("[PumpkinAH] {w}");
    }
    let count = store.data.listings.len();
    *lock() = Some(State {
        cfg: settings.cfg,
        gui: settings.gui,
        lang: settings.lang,
        store,
        sessions: HashMap::new(),
        currency: None,
        expiry_task: None,
    });
    tracing::info!("[PumpkinAH] Loaded {count} listing(s).");
}

pub fn shutdown() -> Option<State> {
    lock().take()
}

/// Saves the store and logs a failure. Returns whether it worked.
pub fn save(st: &State) -> bool {
    match st.store.save() {
        Ok(()) => true,
        Err(e) => {
            tracing::error!("[PumpkinAH] Could not save listings: {e}");
            false
        }
    }
}
