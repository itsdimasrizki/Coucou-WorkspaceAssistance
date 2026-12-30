// Preferences stored as plain JSON in ~/.config/coucou/settings.json.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub use crate::platform::config_dir;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherItem {
    pub id: String,
    pub name: String,
    /// "app" | "folder" | "url"
    pub kind: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// "primary" = main display, "cursor" = display under cursor (falls back to primary on Wayland).
    #[serde(default = "default_screen")]
    pub screen: String,
    /// Logical pixels below the top screen edge (default 32 on GNOME, 0 otherwise).
    #[serde(default = "default_top_offset")]
    pub top_offset: f64,
    /// Seconds after mouse leaves the expanded pill before auto-collapsing.
    #[serde(default = "default_auto_close")]
    pub auto_close_seconds: f64,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_launchers")]
    pub launchers: Vec<LauncherItem>,
}

fn default_screen() -> String {
    "primary".to_string()
}

fn default_top_offset() -> f64 {
    crate::platform::default_top_inset()
}

fn default_auto_close() -> f64 {
    1.8
}

pub fn default_launchers() -> Vec<LauncherItem> {
    vec![
        LauncherItem {
            id: "files".into(),
            name: "Files".into(),
            kind: "folder".into(),
            target: "~".into(),
        },
        LauncherItem {
            id: "terminal".into(),
            name: "Terminal".into(),
            kind: "app".into(),
            target: "terminal".into(),
        },
        LauncherItem {
            id: "vscode".into(),
            name: "VS Code".into(),
            kind: "app".into(),
            target: "code".into(),
        },
        LauncherItem {
            id: "browser".into(),
            name: "Browser".into(),
            kind: "url".into(),
            target: "https://www.google.com".into(),
        },
    ]
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            screen: default_screen(),
            top_offset: default_top_offset(),
            auto_close_seconds: default_auto_close(),
            autostart: false,
            launchers: default_launchers(),
        }
    }
}

fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn load() -> Settings {
    let mut s: Settings = match std::fs::read(settings_path()) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => Settings::default(),
    };
    if s.screen != "primary" && s.screen != "cursor" {
        s.screen = default_screen();
    }
    if !s.top_offset.is_finite() || s.top_offset < 0.0 || s.top_offset > 300.0 {
        s.top_offset = default_top_offset();
    }
    if !s.auto_close_seconds.is_finite() || s.auto_close_seconds < 0.3 || s.auto_close_seconds > 60.0
    {
        s.auto_close_seconds = default_auto_close();
    }
    s
}

pub fn save(settings: &Settings) -> std::io::Result<()> {
    let dir = config_dir();
    crate::platform::ensure_private_dir(&dir)?;
    let json = serde_json::to_vec_pretty(settings)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(settings_path(), json)
}
