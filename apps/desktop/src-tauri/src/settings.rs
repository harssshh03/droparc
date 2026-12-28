//! Settings and history, kept in memory and written to disk only when they change.
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::logfile::{data_dir, log};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Keys tapped while dragging a file, one per wheel: "shift", "ctrl" or "alt"
    pub convert_key: String,
    pub tools_key: String,
    pub files_key: String,
    /// Opens the quick panel from anywhere
    pub panel_shortcut: String,
    pub sticker_shortcut: String,
    pub output_folder: Option<String>,
    pub quality: u8,
    pub pdf_dpi: u32,
    pub sound: bool,
    pub clipboard_history: bool,
    /// The welcome screen was seen
    pub welcomed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            convert_key: "shift".into(),
            tools_key: "ctrl".into(),
            files_key: "alt".into(),
            panel_shortcut: "Ctrl+Shift+Space".into(),
            sticker_shortcut: "Ctrl+Shift+S".into(),
            output_folder: None,
            quality: 88,
            pdf_dpi: 144,
            sound: true,
            clipboard_history: false,
            welcomed: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryItem {
    pub input: String,
    pub action: String,
    pub output: String,
    pub timestamp: u64,
}

static SETTINGS: Mutex<Option<Settings>> = Mutex::new(None);
static HISTORY: Mutex<Option<Vec<HistoryItem>>> = Mutex::new(None);

pub fn read_json<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_str(&std::fs::read_to_string(data_dir().join(name)).ok()?).ok()
}

/// Writes to a second file first, so a crash can't leave a half-written one.
pub fn write_json<T: Serialize>(name: &str, v: &T) -> Result<(), String> {
    let run = || -> std::io::Result<()> {
        std::fs::create_dir_all(data_dir())?;
        let tmp = data_dir().join(format!("{name}.new"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
        std::fs::rename(tmp, data_dir().join(name))
    };
    run().map_err(|e| {
        log(format!("could not save {name}: {e}"));
        format!("Could not save: {e}")
    })
}

pub fn get() -> Settings {
    let mut g = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(|| read_json("settings.json").unwrap_or_default()).clone()
}

pub fn set(s: Settings) -> Result<(), String> {
    // Reading the history first moves an old one out of settings.json before that is replaced.
    with_history(|_| ());
    write_json("settings.json", &s)?;
    *SETTINGS.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
    apply();
    Ok(())
}

/// Pushes the current settings to the parts that use them.
pub fn apply() {
    let s = get();
    droparc_engine::set_prefs(droparc_engine::Prefs { quality: s.quality, pdf_dpi: s.pdf_dpi, output_dir: s.output_folder.map(PathBuf::from) });
    crate::hook::set_keys([&s.convert_key, &s.tools_key, &s.files_key]);
    crate::clip::set_history(s.clipboard_history);
}

fn with_history<R>(f: impl FnOnce(&mut Vec<HistoryItem>) -> R) -> R {
    let mut g = HISTORY.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| read_json("history.json").or_else(old_history).unwrap_or_default()))
}

/// Before 0.3 the history was part of settings.json. Moves it to its own file.
fn old_history() -> Option<Vec<HistoryItem>> {
    #[derive(Deserialize)]
    struct Old {
        history: Vec<HistoryItem>,
    }
    let h = read_json::<Old>("settings.json")?.history;
    let _ = write_json("history.json", &h);
    Some(h)
}

pub fn history() -> Vec<HistoryItem> {
    with_history(|h| h.clone())
}

pub fn clear_history() {
    with_history(|h| {
        h.clear();
        let _ = write_json("history.json", h);
    })
}

pub fn record(input: &str, action: &str, output: &str) {
    let timestamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    with_history(|h| {
        h.insert(0, HistoryItem { input: input.into(), action: action.into(), output: output.into(), timestamp });
        h.truncate(100);
        let _ = write_json("history.json", h);
    })
}
