// Clipboard history watcher persisted in config_dir()/clipboard.json.
// Uses GTK main-thread polling on Linux and hidden PowerShell polling on Windows.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter, Manager};

use crate::{island, platform};

const MAX_ITEMS: usize = 25;
const MAX_TEXT_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipItem {
    pub id: String,
    pub text: String,
    pub timestamp: u64,
}

pub struct ClipboardState {
    items: Mutex<Vec<ClipItem>>,
}

impl Default for ClipboardState {
    fn default() -> Self {
        Self {
            items: Mutex::new(load_from_disk()),
        }
    }
}

fn clipboard_path() -> PathBuf {
    platform::config_dir().join("clipboard.json")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn load_from_disk() -> Vec<ClipItem> {
    match std::fs::read(clipboard_path()) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn save_to_disk(items: &[ClipItem]) {
    if platform::ensure_private_dir(&platform::config_dir()).is_err() {
        return;
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(items) {
        let _ = std::fs::write(clipboard_path(), bytes);
    }
}

fn push_text(items: &mut Vec<ClipItem>, raw: &str) -> bool {
    if raw.trim().is_empty() || raw.len() > MAX_TEXT_BYTES {
        return false;
    }
    if items.first().map(|f| f.text.as_str()) == Some(raw) {
        return false;
    }
    items.retain(|i| i.text != raw);
    let ts = now_ms();
    items.insert(
        0,
        ClipItem {
            id: format!("c-{ts}-{}", items.len()),
            text: raw.to_string(),
            timestamp: ts,
        },
    );
    items.truncate(MAX_ITEMS);
    true
}

fn record_and_emit(app: &AppHandle, text: &str) {
    let state = app.state::<ClipboardState>();
    let updated = {
        let mut guard = state.items.lock().unwrap();
        if push_text(&mut guard, text) {
            save_to_disk(&guard);
            Some(guard.clone())
        } else {
            None
        }
    };
    if let Some(items) = updated {
        let _ = app.emit_to(island::WINDOW_LABEL, "clipboard-changed", items);
    }
}

pub fn load(state: &ClipboardState) -> Vec<ClipItem> {
    state.items.lock().unwrap().clone()
}

pub fn remove(state: &ClipboardState, id: &str) -> Vec<ClipItem> {
    let mut guard = state.items.lock().unwrap();
    guard.retain(|i| i.id != id);
    save_to_disk(&guard);
    guard.clone()
}

pub fn clear(state: &ClipboardState) -> Vec<ClipItem> {
    let mut guard = state.items.lock().unwrap();
    guard.clear();
    save_to_disk(&guard);
    Vec::new()
}

#[cfg(target_os = "linux")]
pub fn start_watcher(app: AppHandle) {
    let app_for_thread = app.clone();
    let _ = app.run_on_main_thread(move || {
        // Periodic safe check on the GTK main thread catches both native X11
        // and Wayland→XWayland clipboard updates reliably with zero unsafe code.
        let clipboard = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
        let app_handle = app_for_thread.clone();
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(900), move || {
            let app_cb = app_handle.clone();
            clipboard.request_text(move |_, maybe_text| {
                let Some(text) = maybe_text else { return };
                record_and_emit(&app_cb, text);
            });
            gtk::glib::ControlFlow::Continue
        });
    });
}

#[cfg(target_os = "windows")]
pub fn start_watcher(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(1200));
        if let Some(text) = platform::run_powershell("Get-Clipboard -Raw") {
            let trimmed = text.trim_end_matches(&['\r', '\n'][..]);
            if !trimmed.is_empty() {
                record_and_emit(&app, trimmed);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupes_and_caps_clipboard_history() {
        let mut items = Vec::new();
        assert!(!push_text(&mut items, "   "));
        assert!(push_text(&mut items, "first"));
        assert!(push_text(&mut items, "second"));
        assert!(!push_text(&mut items, "second"));
        assert!(push_text(&mut items, "first"));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].text, "first");
        assert_eq!(items[1].text, "second");

        for i in 0..30 {
            push_text(&mut items, &format!("item-{i}"));
        }
        assert_eq!(items.len(), MAX_ITEMS);
        assert_eq!(items[0].text, "item-29");
    }
}
