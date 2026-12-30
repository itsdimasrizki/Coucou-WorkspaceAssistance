// Media controller: MPRIS over D-Bus (`busctl`) on Linux, SMTC via hidden PowerShell on Windows.
// Automatically reads Chrome, Brave, Edge, Spotify, VLC, and other system media sessions.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaState {
    pub available: bool,
    pub player: String,
    pub status: String,
    pub title: String,
    pub artist: String,
    pub art_url: Option<String>,
    pub position_us: i64,
    pub length_us: i64,
    pub can_seek: bool,
}

#[cfg(any(target_os = "linux", test))]
fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

// ── Linux (MPRIS / busctl) ────────────────────────────────────────────────────

#[cfg(target_os = "linux")]
mod imp {
    use super::{base64_encode, MediaState};
    use serde_json::Value;
    use std::path::Path;
    use std::process::Command;

    const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";
    const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";
    const MPRIS_IFACE: &str = "org.mpris.MediaPlayer2.Player";
    const MAX_ART_BYTES: u64 = 512 * 1024;

    fn run_busctl_json(args: &[&str]) -> Option<Value> {
        let out = Command::new("busctl").args(args).output().ok()?;
        if !out.status.success() {
            return None;
        }
        serde_json::from_slice(&out.stdout).ok()
    }

    fn list_players() -> Vec<String> {
        let Some(val) = run_busctl_json(&["--user", "--json=short", "list"]) else {
            return Vec::new();
        };
        let Some(arr) = val.as_array() else {
            return Vec::new();
        };
        arr.iter()
            .filter_map(|entry| entry.get("name")?.as_str())
            .filter(|name| name.starts_with(MPRIS_PREFIX))
            .map(|s| s.to_string())
            .collect()
    }

    fn get_property(bus: &str, prop: &str) -> Option<Value> {
        let val = run_busctl_json(&[
            "--user",
            "--json=short",
            "get-property",
            bus,
            MPRIS_PATH,
            MPRIS_IFACE,
            prop,
        ])?;
        val.get("data").cloned()
    }

    pub(super) fn pretty_player_name(bus: &str) -> String {
        let raw = bus.strip_prefix(MPRIS_PREFIX).unwrap_or(bus);
        let base = raw.split('.').next().unwrap_or(raw);
        let mut chars = base.chars();
        match chars.next() {
            Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
            None => "Media".into(),
        }
    }

    fn pick_player() -> Option<(String, String)> {
        let players = list_players();
        if players.is_empty() {
            return None;
        }
        let mut first: Option<(String, String)> = None;
        for bus in players {
            let status = get_property(&bus, "PlaybackStatus")
                .and_then(|v| v.as_str().map(|s| s.to_string()))
                .unwrap_or_else(|| "Stopped".into());
            if status == "Playing" {
                return Some((bus, status));
            }
            if first.is_none() {
                first = Some((bus, status));
            }
        }
        first
    }

    fn variant_str(v: &Value) -> Option<String> {
        if let Some(s) = v.as_str() {
            return Some(s.to_string());
        }
        v.get("data")?.as_str().map(|s| s.to_string())
    }

    pub(super) fn variant_i64(v: &Value) -> Option<i64> {
        if let Some(n) = v.as_i64() {
            return Some(n);
        }
        if let Some(u) = v.as_u64() {
            return i64::try_from(u).ok();
        }
        if let Some(data) = v.get("data") {
            if let Some(n) = data.as_i64() {
                return Some(n);
            }
            if let Some(u) = data.as_u64() {
                return i64::try_from(u).ok();
            }
        }
        None
    }

    fn variant_artist(v: &Value) -> String {
        let arr = v
            .get("data")
            .and_then(|d| d.as_array())
            .or_else(|| v.as_array());
        if let Some(items) = arr {
            let joined: Vec<&str> = items.iter().filter_map(|x| x.as_str()).collect();
            if !joined.is_empty() {
                return joined.join(", ");
            }
        }
        variant_str(v).unwrap_or_default()
    }

    pub(super) fn percent_decode(s: &str) -> String {
        let bytes = s.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                if let (Some(h1), Some(h2)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((h1 << 4) | h2);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        String::from_utf8_lossy(&out).to_string()
    }

    fn hex_val(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }

    fn resolve_art_url(raw: &str) -> Option<String> {
        if raw.starts_with("http://") || raw.starts_with("https://") || raw.starts_with("data:") {
            return Some(raw.to_string());
        }
        if let Some(encoded_path) = raw.strip_prefix("file://") {
            let decoded = percent_decode(encoded_path);
            let path = Path::new(&decoded);
            let meta = std::fs::metadata(path).ok()?;
            if !meta.is_file() || meta.len() > MAX_ART_BYTES {
                return None;
            }
            let bytes = std::fs::read(path).ok()?;
            let mime = match path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_lowercase())
                .as_deref()
            {
                Some("png") => "image/png",
                Some("webp") => "image/webp",
                Some("gif") => "image/gif",
                _ => "image/jpeg",
            };
            return Some(format!("data:{mime};base64,{}", base64_encode(&bytes)));
        }
        None
    }

    pub fn status() -> MediaState {
        let Some((bus, playback)) = pick_player() else {
            return MediaState::default();
        };
        let meta = get_property(&bus, "Metadata");
        let mut title = String::new();
        let mut artist = String::new();
        let mut art_url = None;
        let mut length_us: i64 = 0;

        if let Some(Value::Object(map)) = meta {
            if let Some(v) = map.get("xesam:title") {
                title = variant_str(v).unwrap_or_default();
            }
            if let Some(v) = map.get("xesam:artist") {
                artist = variant_artist(v);
            }
            if let Some(v) = map.get("mpris:artUrl") {
                if let Some(raw) = variant_str(v) {
                    art_url = resolve_art_url(&raw);
                }
            }
            if let Some(v) = map.get("mpris:length") {
                length_us = variant_i64(v).unwrap_or(0).max(0);
            }
        }

        let position_us = get_property(&bus, "Position")
            .and_then(|v| variant_i64(&v))
            .unwrap_or(0)
            .max(0);

        let can_seek = get_property(&bus, "CanSeek")
            .and_then(|v| v.as_bool())
            .unwrap_or(length_us > 0);

        let player = pretty_player_name(&bus);
        if title.is_empty() {
            title = player.clone();
        }

        MediaState {
            available: true,
            player,
            status: playback,
            title,
            artist,
            art_url,
            position_us,
            length_us,
            can_seek,
        }
    }

    pub fn control(action: &str) -> Result<(), String> {
        let method = match action {
            "play_pause" => "PlayPause",
            "next" => "Next",
            "previous" => "Previous",
            "stop" => "Stop",
            other => return Err(format!("Unknown media action: {other}")),
        };
        let Some((bus, _)) = pick_player() else {
            return Err("No active MPRIS media player".into());
        };
        let status = Command::new("busctl")
            .args(["--user", "call", &bus, MPRIS_PATH, MPRIS_IFACE, method])
            .status()
            .map_err(|e| format!("busctl failed: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("MPRIS {method} failed"))
        }
    }

    pub fn seek(position_us: i64) -> Result<(), String> {
        let target = position_us.max(0);
        let Some((bus, _)) = pick_player() else {
            return Err("No active MPRIS media player".into());
        };

        let track_id = get_property(&bus, "Metadata")
            .and_then(|m| m.get("mpris:trackid").cloned())
            .and_then(|v| variant_str(&v))
            .filter(|id| id.starts_with('/'));

        if let Some(tid) = track_id {
            let pos_arg = target.to_string();
            let status = Command::new("busctl")
                .args([
                    "--user",
                    "call",
                    &bus,
                    MPRIS_PATH,
                    MPRIS_IFACE,
                    "SetPosition",
                    "ox",
                    &tid,
                    &pos_arg,
                ])
                .status();
            if status.map(|s| s.success()).unwrap_or(false) {
                return Ok(());
            }
        }

        let current = get_property(&bus, "Position")
            .and_then(|v| variant_i64(&v))
            .unwrap_or(0);
        let offset = target.saturating_sub(current).to_string();
        let status = Command::new("busctl")
            .args([
                "--user",
                "call",
                &bus,
                MPRIS_PATH,
                MPRIS_IFACE,
                "Seek",
                "x",
                &offset,
            ])
            .status()
            .map_err(|e| format!("busctl seek failed: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("MPRIS Seek failed".into())
        }
    }
}

// ── Windows (SMTC / WinRT via hidden PowerShell) ─────────────────────────────

#[cfg(target_os = "windows")]
mod imp {
    use super::MediaState;
    use crate::platform;
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SmtcPayload {
        available: bool,
        player: String,
        status: String,
        title: String,
        artist: String,
        art_url: Option<String>,
        position_us: i64,
        length_us: i64,
        can_seek: bool,
    }

    const SMTC_PREAMBLE: &str = r#"
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager,Windows.Media.Control,ContentType=WindowsRuntime]
$null = [Windows.Storage.Streams.DataReader,Windows.Storage.Streams,ContentType=WindowsRuntime]
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | ? { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Await($op, $type) {
  $t = $asTaskGeneric.MakeGenericMethod($type).Invoke($null, @($op))
  $t.Wait(-1) | Out-Null
  $t.Result
}
$mgr = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$sessions = $mgr.GetSessions()
$sess = $null
foreach ($s in $sessions) {
  if ($s.GetPlaybackInfo().PlaybackStatus.ToString() -eq 'Playing') { $sess = $s; break }
}
if (-not $sess) { $sess = $mgr.GetCurrentSession() }
"#;

    pub fn status() -> MediaState {
        let script = format!(
            r#"{SMTC_PREAMBLE}
if (-not $sess) {{ '{"available":false}'; exit 0 }}
$info = $sess.GetPlaybackInfo()
$tl = $sess.GetTimelineProperties()
$props = Await ($sess.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
$art = $null
try {{
  if ($props.Thumbnail) {{
    $stream = Await ($props.Thumbnail.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType])
    $size = [uint32][Math]::Min($stream.Size, 524288)
    $reader = [Windows.Storage.Streams.DataReader]::new($stream.GetInputStreamAt(0))
    $null = Await ($reader.LoadAsync($size)) ([uint32])
    $bytes = New-Object byte[] $size
    $reader.ReadBytes($bytes)
    $mime = if ($stream.ContentType) {{ $stream.ContentType }} else {{ 'image/png' }}
    $art = "data:$mime;base64," + [Convert]::ToBase64String($bytes)
    $reader.Dispose()
  }}
}} catch {{}}
$app = $sess.SourceAppUserModelId
if ($app -match 'chrome') {{ $app = 'Chrome' }}
elseif ($app -match 'brave') {{ $app = 'Brave' }}
elseif ($app -match 'msedge') {{ $app = 'Edge' }}
elseif ($app -match 'spotify') {{ $app = 'Spotify' }}
elseif ($app -match 'firefox') {{ $app = 'Firefox' }}
$obj = @{{
  available = $true
  player = [string]$app
  status = $info.PlaybackStatus.ToString()
  title = [string]$props.Title
  artist = [string]$props.Artist
  artUrl = $art
  positionUs = [int64]($tl.Position.TotalMilliseconds * 1000)
  lengthUs = [int64]($tl.EndTime.TotalMilliseconds * 1000)
  canSeek = [bool]($tl.EndTime.TotalMilliseconds -gt 0)
}}
$obj | ConvertTo-Json -Compress
"#
        );

        let Some(raw) = platform::run_powershell(&script) else {
            return MediaState::default();
        };
        let Ok(p) = serde_json::from_str::<SmtcPayload>(raw.trim()) else {
            return MediaState::default();
        };
        if !p.available {
            return MediaState::default();
        }
        MediaState {
            available: true,
            player: if p.player.is_empty() { "Media".into() } else { p.player },
            status: p.status,
            title: if p.title.is_empty() { p.player } else { p.title },
            artist: p.artist,
            art_url: p.art_url,
            position_us: p.position_us.max(0),
            length_us: p.length_us.max(0),
            can_seek: p.can_seek,
        }
    }

    pub fn control(action: &str) -> Result<(), String> {
        let call = match action {
            "play_pause" => "TryTogglePlayPauseAsync()",
            "next" => "TrySkipNextAsync()",
            "previous" => "TrySkipPreviousAsync()",
            "stop" => "TryStopAsync()",
            other => return Err(format!("Unknown media action: {other}")),
        };
        let script = format!(
            r#"{SMTC_PREAMBLE}
if (-not $sess) {{ exit 1 }}
$null = Await ($sess.{call}) ([bool])
"#
        );
        if platform::run_powershell(&script).is_some() {
            Ok(())
        } else {
            Err(format!("SMTC {action} failed"))
        }
    }

    pub fn seek(position_us: i64) -> Result<(), String> {
        let ticks = position_us.max(0).saturating_mul(10);
        let script = format!(
            r#"{SMTC_PREAMBLE}
if (-not $sess) {{ exit 1 }}
$null = Await ($sess.TryChangePlaybackPositionAsync([int64]{ticks})) ([bool])
"#
        );
        if platform::run_powershell(&script).is_some() {
            Ok(())
        } else {
            Err("SMTC seek failed".into())
        }
    }
}

pub fn status() -> MediaState {
    imp::status()
}

pub fn control(action: &str) -> Result<(), String> {
    imp::control(action)
}

pub fn seek(position_us: i64) -> Result<(), String> {
    imp::seek(position_us)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_encodes_properly() {
        assert_eq!(base64_encode(b"coucou"), "Y291Y291");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_mpris_helpers_work() {
        use serde_json::Value;
        assert_eq!(
            imp::percent_decode("/home/a%20b/c%23d.jpg"),
            "/home/a b/c#d.jpg"
        );
        assert_eq!(
            imp::pretty_player_name("org.mpris.MediaPlayer2.spotify"),
            "Spotify"
        );
        assert_eq!(
            imp::pretty_player_name("org.mpris.MediaPlayer2.chromium.instance1234"),
            "Chromium"
        );
        let plain: Value = serde_json::from_str("1234567").unwrap();
        let wrapped: Value = serde_json::from_str(r#"{"type":"x","data":9876543}"#).unwrap();
        let bad: Value = serde_json::from_str(r#"{"type":"s","data":"nope"}"#).unwrap();
        assert_eq!(imp::variant_i64(&plain), Some(1234567));
        assert_eq!(imp::variant_i64(&wrapped), Some(9876543));
        assert_eq!(imp::variant_i64(&bad), None);
    }
}
