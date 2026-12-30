// Local directory browser helpers and persistent Multi-Note Scratchpad storage.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::platform;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntryItem {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirListing {
    pub path: String,
    pub display_path: String,
    pub parent: Option<String>,
    pub entries: Vec<DirEntryItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickDir {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteItem {
    pub id: String,
    pub title: String,
    pub content: String,
    pub updated_at: u64,
}

fn notes_path() -> PathBuf {
    platform::config_dir().join("notes.json")
}

fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    platform::ensure_private_dir(&platform::config_dir()).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

// ── Directory Browser ─────────────────────────────────────────────────────────

fn expand_dir(raw: Option<String>) -> PathBuf {
    let home = platform::home_dir();
    match raw.as_deref().map(str::trim) {
        None | Some("") | Some("~") => home,
        Some(s) => {
            if let Some(rest) = s.strip_prefix("~/") {
                home.join(rest)
            } else {
                PathBuf::from(s)
            }
        }
    }
}

fn format_display_path(abs: &Path) -> String {
    let home = platform::home_dir();
    if let Ok(rel) = abs.strip_prefix(&home) {
        if rel.as_os_str().is_empty() {
            return "~".to_string();
        }
        return format!("~/{}", rel.to_string_lossy());
    }
    abs.to_string_lossy().to_string()
}

pub fn quick_dirs() -> Vec<QuickDir> {
    let home = platform::home_dir();
    let mut dirs = vec![QuickDir {
        name: "Home".into(),
        path: home.to_string_lossy().to_string(),
    }];
    for name in ["Desktop", "Downloads", "Documents", "Pictures", "Projects"] {
        let candidate = home.join(name);
        if candidate.is_dir() {
            dirs.push(QuickDir {
                name: name.into(),
                path: candidate.to_string_lossy().to_string(),
            });
        }
    }
    dirs
}

pub fn list_dir(path: Option<String>, show_hidden: bool) -> Result<DirListing, String> {
    let target = expand_dir(path);
    let resolved = if target.is_dir() {
        target
    } else if target.exists() {
        target
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(platform::home_dir)
    } else {
        return Err(format!("Directory not found: {}", target.to_string_lossy()));
    };

    let abs = resolved.canonicalize().unwrap_or(resolved);
    let read = std::fs::read_dir(&abs)
        .map_err(|e| format!("Cannot read {}: {e}", abs.to_string_lossy()))?;

    let mut entries = Vec::new();
    for item in read.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        let item_path = item.path();
        let meta = std::fs::metadata(&item_path).ok();
        let is_dir = meta
            .as_ref()
            .map(|m| m.is_dir())
            .unwrap_or_else(|| item.file_type().map(|t| t.is_dir()).unwrap_or(false));
        let size = if is_dir {
            0
        } else {
            meta.as_ref().map(|m| m.len()).unwrap_or(0)
        };
        entries.push(DirEntryItem {
            path: item_path.to_string_lossy().to_string(),
            name,
            is_dir,
            size,
        });
    }

    entries.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    let parent = abs
        .parent()
        .map(|p| p.to_string_lossy().to_string());

    Ok(DirListing {
        display_path: format_display_path(&abs),
        path: abs.to_string_lossy().to_string(),
        parent,
        entries,
    })
}

// ── Multi-Note Scratchpad ─────────────────────────────────────────────────────

pub fn notes_load() -> Vec<NoteItem> {
    match std::fs::read(notes_path()) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub fn notes_save(notes: Vec<NoteItem>) -> Result<(), String> {
    save_json(&notes_path(), &notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_dir_sorts_dirs_first_and_filters_hidden() {
        let base = std::env::temp_dir().join(format!("coucou-dir-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("zeta")).unwrap();
        std::fs::create_dir_all(base.join("Alpha")).unwrap();
        std::fs::write(base.join("b.txt"), b"hello").unwrap();
        std::fs::write(base.join("a.txt"), b"hi").unwrap();
        std::fs::write(base.join(".secret"), b"x").unwrap();

        let visible = list_dir(Some(base.to_string_lossy().to_string()), false).unwrap();
        let names: Vec<&str> = visible.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "zeta", "a.txt", "b.txt"]);
        assert!(visible.entries[0].is_dir);
        assert!(!visible.entries[2].is_dir);

        let all = list_dir(Some(base.to_string_lossy().to_string()), true).unwrap();
        assert!(all.entries.iter().any(|e| e.name == ".secret"));

        // Dropping a file path resolves to its parent directory.
        let from_file = list_dir(Some(base.join("b.txt").to_string_lossy().to_string()), false).unwrap();
        assert_eq!(from_file.path, base.canonicalize().unwrap().to_string_lossy());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn note_round_trip_json() {
        let note = NoteItem {
            id: "n1".into(),
            title: "Quick".into(),
            content: "hello".into(),
            updated_at: 1234,
        };
        let json = serde_json::to_string(&note).unwrap();
        let parsed: NoteItem = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.id, "n1");
        assert_eq!(parsed.updated_at, 1234);
    }
}
