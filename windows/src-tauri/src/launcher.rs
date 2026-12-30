// Quick launcher for applications, folders, URLs, and browser search tabs
// (Brave on Linux, Chrome on Windows).

use std::path::PathBuf;
use std::process::Command;

use crate::platform;

fn expand_home(raw: &str) -> String {
    if raw == "~" {
        return platform::home_dir().to_string_lossy().to_string();
    }
    if let Some(rest) = raw.strip_prefix("~/") {
        return platform::home_dir().join(rest).to_string_lossy().to_string();
    }
    raw.to_string()
}

fn spawn_terminal() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    let candidates = [
        "ptyxis",
        "gnome-terminal",
        "kgx",
        "x-terminal-emulator",
        "alacritty",
        "kitty",
        "xterm",
    ];
    #[cfg(target_os = "windows")]
    let candidates = ["wt", "pwsh", "powershell", "cmd"];

    for bin in candidates {
        if let Some(path) = platform::find_on_path(bin) {
            if Command::new(path).spawn().is_ok() {
                return Ok(());
            }
        }
    }
    Err("No supported terminal emulator found on PATH".into())
}

fn encode_query_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn build_search_url(raw: &str) -> Option<String> {
    let q = raw.trim();
    if q.is_empty() {
        return None;
    }
    if q.starts_with("http://") || q.starts_with("https://") {
        return Some(q.to_string());
    }
    if !q.contains(char::is_whitespace) {
        if q.starts_with("localhost") || q.starts_with("127.0.0.1") {
            return Some(format!("http://{q}"));
        }
        if q.contains('.') {
            return Some(format!("https://{q}"));
        }
    }
    Some(format!(
        "https://www.google.com/search?q={}",
        encode_query_component(q)
    ))
}

pub fn search_in_brave(query: &str) -> Result<(), String> {
    let Some(url) = build_search_url(query) else {
        return Ok(());
    };

    #[cfg(target_os = "linux")]
    {
        for bin in ["brave-browser", "brave-browser-stable", "brave"] {
            if let Some(path) = platform::find_on_path(bin) {
                if Command::new(path).arg(&url).spawn().is_ok() {
                    return Ok(());
                }
            }
        }
        let snap_brave = PathBuf::from("/snap/bin/brave");
        if snap_brave.exists() && Command::new(snap_brave).arg(&url).spawn().is_ok() {
            return Ok(());
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(chrome) = platform::find_on_path("chrome") {
            if Command::new(chrome).arg(&url).spawn().is_ok() {
                return Ok(());
            }
        }
        for candidate in [
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        ] {
            let p = PathBuf::from(candidate);
            if p.exists() && Command::new(p).arg(&url).spawn().is_ok() {
                return Ok(());
            }
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let p = PathBuf::from(local).join(r"Google\Chrome\Application\chrome.exe");
            if p.exists() && Command::new(p).arg(&url).spawn().is_ok() {
                return Ok(());
            }
        }
    }

    platform::open_url(&url);
    Ok(())
}

pub fn launch_item(kind: &str, target: &str) -> Result<(), String> {
    let target = target.trim();
    if target.is_empty() {
        return Err("Target is empty".into());
    }

    match kind {
        "url" => {
            if !(target.starts_with("http://") || target.starts_with("https://")) {
                return Err("URL must start with http:// or https://".into());
            }
            platform::open_url(target);
            Ok(())
        }
        "folder" => {
            let expanded = expand_home(target);
            let p = PathBuf::from(&expanded);
            if !p.exists() {
                return Err(format!("Path does not exist: {expanded}"));
            }
            platform::reveal_folder(&expanded);
            Ok(())
        }
        "app" => {
            if target == "terminal" {
                return spawn_terminal();
            }
            let parts: Vec<&str> = target.split_whitespace().collect();
            let prog = parts[0];
            let args = &parts[1..];
            let mut cmd = if let Some(found) = platform::find_on_path(prog) {
                Command::new(found)
            } else {
                Command::new(prog)
            };
            cmd.args(args);
            cmd.spawn()
                .map(|_| ())
                .map_err(|e| format!("Failed to launch '{prog}': {e}"))
        }
        other => Err(format!("Unknown launcher kind: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_search_or_url_properly() {
        assert_eq!(build_search_url("   "), None);
        assert_eq!(
            build_search_url("https://github.com"),
            Some("https://github.com".into())
        );
        assert_eq!(
            build_search_url("youtube.com"),
            Some("https://youtube.com".into())
        );
        assert_eq!(
            build_search_url("localhost:3000"),
            Some("http://localhost:3000".into())
        );
        assert_eq!(
            build_search_url("rust tauri linux"),
            Some("https://www.google.com/search?q=rust+tauri+linux".into())
        );
    }
}
