// Cross-platform system monitor (CPU, RAM, battery, network speed, volume).

use serde::Serialize;
use std::sync::Mutex;
use std::time::Instant;

#[derive(Default)]
pub struct SystemState {
    prev_cpu: Mutex<Option<(u64, u64)>>,
    prev_net: Mutex<Option<(u64, u64, Instant)>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemStats {
    pub cpu_percent: u8,
    pub mem_used_gb: f64,
    pub mem_total_gb: f64,
    pub mem_percent: u8,
    pub battery_percent: Option<u8>,
    pub battery_charging: bool,
    pub volume_percent: Option<u8>,
    pub volume_muted: bool,
    pub net_rx_bps: u64,
    pub net_tx_bps: u64,
}

// ── Linux (/proc + /sys + wpctl/pactl) ────────────────────────────────────────

#[cfg(target_os = "linux")]
mod imp {
    use super::{SystemState, SystemStats};
    use std::path::Path;
    use std::process::Command;
    use std::time::Instant;

    fn read_cpu_ticks() -> Option<(u64, u64)> {
        let content = std::fs::read_to_string("/proc/stat").ok()?;
        let line = content.lines().next()?;
        let mut parts = line.split_whitespace();
        if parts.next()? != "cpu" {
            return None;
        }
        let vals: Vec<u64> = parts.filter_map(|p| p.parse::<u64>().ok()).collect();
        if vals.len() < 4 {
            return None;
        }
        let idle = vals[3].saturating_add(*vals.get(4).unwrap_or(&0));
        let total: u64 = vals.iter().sum();
        Some((total, idle))
    }

    fn read_memory() -> (f64, f64, u8) {
        let Ok(content) = std::fs::read_to_string("/proc/meminfo") else {
            return (0.0, 0.0, 0);
        };
        let mut total_kb: u64 = 0;
        let mut avail_kb: u64 = 0;
        for line in content.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            }
        }
        if total_kb == 0 {
            return (0.0, 0.0, 0);
        }
        let used_kb = total_kb.saturating_sub(avail_kb);
        let total_gb = (total_kb as f64 / 1_048_576.0 * 10.0).round() / 10.0;
        let used_gb = (used_kb as f64 / 1_048_576.0 * 10.0).round() / 10.0;
        let pct = ((used_kb as f64 / total_kb as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8;
        (used_gb, total_gb, pct)
    }

    pub(super) fn parse_proc_net_dev(content: &str) -> (u64, u64) {
        let mut rx_total: u64 = 0;
        let mut tx_total: u64 = 0;
        for line in content.lines().skip(2) {
            let Some((iface, rest)) = line.split_once(':') else {
                continue;
            };
            let iface = iface.trim();
            if iface == "lo" || iface.is_empty() {
                continue;
            }
            let cols: Vec<u64> = rest
                .split_whitespace()
                .filter_map(|t| t.parse::<u64>().ok())
                .collect();
            if cols.len() >= 9 {
                rx_total = rx_total.saturating_add(cols[0]);
                tx_total = tx_total.saturating_add(cols[8]);
            }
        }
        (rx_total, tx_total)
    }

    fn read_net_bytes() -> Option<(u64, u64)> {
        let content = std::fs::read_to_string("/proc/net/dev").ok()?;
        Some(parse_proc_net_dev(&content))
    }

    fn read_battery() -> (Option<u8>, bool) {
        let dir = Path::new("/sys/class/power_supply");
        let Ok(entries) = std::fs::read_dir(dir) else {
            return (None, false);
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("BAT") {
                continue;
            }
            let path = entry.path();
            let cap = std::fs::read_to_string(path.join("capacity"))
                .ok()
                .and_then(|s| s.trim().parse::<u8>().ok())
                .map(|v| v.min(100));
            let status = std::fs::read_to_string(path.join("status"))
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            let charging = status == "charging" || status == "full";
            if cap.is_some() {
                return (cap, charging);
            }
        }
        (None, false)
    }

    pub(super) fn parse_wpctl_volume(output: &str) -> (Option<u8>, bool) {
        let muted = output.contains("[MUTED]");
        let num = output
            .split_whitespace()
            .find_map(|tok| tok.parse::<f64>().ok())
            .map(|v| (v * 100.0).round().clamp(0.0, 100.0) as u8);
        (num, muted)
    }

    fn read_volume() -> (Option<u8>, bool) {
        if let Ok(out) = Command::new("wpctl")
            .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                let parsed = parse_wpctl_volume(&text);
                if parsed.0.is_some() {
                    return parsed;
                }
            }
        }

        let pct = Command::new("pactl")
            .args(["get-sink-volume", "@DEFAULT_SINK@"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| {
                let text = String::from_utf8_lossy(&o.stdout);
                text.split_whitespace()
                    .find_map(|tok| tok.strip_suffix('%')?.parse::<u8>().ok())
                    .map(|v| v.min(100))
            });

        let muted = Command::new("pactl")
            .args(["get-sink-mute", "@DEFAULT_SINK@"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains("yes"))
            .unwrap_or(false);

        (pct, muted)
    }

    pub fn collect(state: &SystemState) -> SystemStats {
        let cpu_percent = if let Some((total, idle)) = read_cpu_ticks() {
            let mut guard = state.prev_cpu.lock().unwrap();
            let pct = match *guard {
                Some((pt, pi)) => {
                    let dt = total.saturating_sub(pt);
                    let di = idle.saturating_sub(pi);
                    if dt > 0 {
                        (((dt.saturating_sub(di)) as f64 / dt as f64) * 100.0)
                            .round()
                            .clamp(0.0, 100.0) as u8
                    } else {
                        0
                    }
                }
                None => 0,
            };
            *guard = Some((total, idle));
            pct
        } else {
            0
        };

        let (net_rx_bps, net_tx_bps) = if let Some((rx, tx)) = read_net_bytes() {
            let now = Instant::now();
            let mut guard = state.prev_net.lock().unwrap();
            let rates = match *guard {
                Some((prx, ptx, prev_at)) => {
                    let secs = now.duration_since(prev_at).as_secs_f64();
                    if secs > 0.1 {
                        let drx = rx.saturating_sub(prx) as f64 / secs;
                        let dtx = tx.saturating_sub(ptx) as f64 / secs;
                        (drx.round() as u64, dtx.round() as u64)
                    } else {
                        (0, 0)
                    }
                }
                None => (0, 0),
            };
            *guard = Some((rx, tx, now));
            rates
        } else {
            (0, 0)
        };

        let (mem_used_gb, mem_total_gb, mem_percent) = read_memory();
        let (battery_percent, battery_charging) = read_battery();
        let (volume_percent, volume_muted) = read_volume();

        SystemStats {
            cpu_percent,
            mem_used_gb,
            mem_total_gb,
            mem_percent,
            battery_percent,
            battery_charging,
            volume_percent,
            volume_muted,
            net_rx_bps,
            net_tx_bps,
        }
    }

    pub fn set_volume(percent: u8) -> Result<(), String> {
        let clamped = percent.min(100);
        let val = format!("{:.2}", clamped as f64 / 100.0);
        if Command::new("wpctl")
            .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &val])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return Ok(());
        }
        let pactl_val = format!("{clamped}%");
        if Command::new("pactl")
            .args(["set-sink-volume", "@DEFAULT_SINK@", &pactl_val])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return Ok(());
        }
        Err("Failed to set volume via wpctl or pactl".into())
    }

    pub fn toggle_mute() -> Result<(), String> {
        if Command::new("wpctl")
            .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return Ok(());
        }
        if Command::new("pactl")
            .args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return Ok(());
        }
        Err("Failed to toggle mute via wpctl or pactl".into())
    }
}

// ── Windows (Win32 CPU/RAM + hidden PowerShell battery/net/audio) ────────────

#[cfg(target_os = "windows")]
mod imp {
    use super::{SystemState, SystemStats};
    use crate::platform;
    use serde::Deserialize;
    use std::time::Instant;
    use ::windows::Win32::Foundation::FILETIME;
    use ::windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use ::windows::Win32::System::Threading::GetSystemTimes;

    fn filetime_u64(ft: FILETIME) -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    }

    fn read_cpu_ticks() -> Option<(u64, u64)> {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()? };
        let idle_u = filetime_u64(idle);
        let total_u = filetime_u64(kernel).saturating_add(filetime_u64(user));
        Some((total_u, idle_u))
    }

    fn read_memory() -> (f64, f64, u8) {
        let mut st = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if unsafe { GlobalMemoryStatusEx(&mut st) }.is_err() || st.ullTotalPhys == 0 {
            return (0.0, 0.0, 0);
        }
        let used = st.ullTotalPhys.saturating_sub(st.ullAvailPhys);
        let total_gb = (st.ullTotalPhys as f64 / 1_073_741_824.0 * 10.0).round() / 10.0;
        let used_gb = (used as f64 / 1_073_741_824.0 * 10.0).round() / 10.0;
        (used_gb, total_gb, st.dwMemoryLoad as u8)
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct WinAux {
        battery_percent: Option<u8>,
        battery_charging: bool,
        rx_bytes: u64,
        tx_bytes: u64,
        volume_percent: Option<u8>,
        volume_muted: bool,
    }

    const AUDIO_TYPE: &str = r#"
Add-Type -TypeDefinition @'
using System.Runtime.InteropServices;
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioEndpointVolume {
  int f(); int g(); int h(); int i();
  int SetMasterVolumeLevelScalar(float fLevel, System.Guid pguidEventContext);
  int j();
  int GetMasterVolumeLevelScalar(out float pfLevel);
  int k(); int l(); int m(); int n();
  int SetMute([MarshalAs(UnmanagedType.Bool)] bool bMute, System.Guid pguidEventContext);
  int GetMute(out bool pbMute);
}
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice { int Activate(ref System.Guid id, int clsCtx, int activationParams, out IAudioEndpointVolume aev); }
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator { int f(); int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice endpoint); }
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumeratorComObject {}
public class CoucouAudio {
  static IAudioEndpointVolume Ep() {
    var enumerator = new MMDeviceEnumeratorComObject() as IMMDeviceEnumerator;
    IMMDevice dev; enumerator.GetDefaultAudioEndpoint(0, 1, out dev);
    var iid = typeof(IAudioEndpointVolume).GUID;
    IAudioEndpointVolume ep; dev.Activate(ref iid, 23, 0, out ep);
    return ep;
  }
  public static float GetVol() { float v; Ep().GetMasterVolumeLevelScalar(out v); return v; }
  public static void SetVol(float v) { Ep().SetMasterVolumeLevelScalar(v, System.Guid.Empty); }
  public static bool GetMute() { bool m; Ep().GetMute(out m); return m; }
  public static void ToggleMute() { var e = Ep(); bool m; e.GetMute(out m); e.SetMute(!m, System.Guid.Empty); }
}
'@
"#;

    fn read_aux() -> Option<WinAux> {
        let script = format!(
            r#"{AUDIO_TYPE}
$bat = Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue | Select-Object -First 1
$rx = 0; $tx = 0
foreach ($s in (Get-NetAdapterStatistics -ErrorAction SilentlyContinue)) {{
  $rx += [uint64]$s.ReceivedBytes
  $tx += [uint64]$s.SentBytes
}}
$vol = $null; $mute = $false
try {{ $vol = [int][Math]::Round([CoucouAudio]::GetVol() * 100); $mute = [bool][CoucouAudio]::GetMute() }} catch {{}}
@{{
  batteryPercent = if ($bat) {{ [int]$bat.EstimatedChargeRemaining }} else {{ $null }}
  batteryCharging = if ($bat) {{ $bat.BatteryStatus -eq 2 -or $bat.BatteryStatus -eq 6 }} else {{ $false }}
  rxBytes = $rx
  txBytes = $tx
  volumePercent = $vol
  volumeMuted = $mute
}} | ConvertTo-Json -Compress
"#
        );
        let raw = platform::run_powershell(&script)?;
        serde_json::from_str::<WinAux>(raw.trim()).ok()
    }

    pub fn collect(state: &SystemState) -> SystemStats {
        let cpu_percent = if let Some((total, idle)) = read_cpu_ticks() {
            let mut guard = state.prev_cpu.lock().unwrap();
            let pct = match *guard {
                Some((pt, pi)) => {
                    let dt = total.saturating_sub(pt);
                    let di = idle.saturating_sub(pi);
                    if dt > 0 {
                        (((dt.saturating_sub(di)) as f64 / dt as f64) * 100.0)
                            .round()
                            .clamp(0.0, 100.0) as u8
                    } else {
                        0
                    }
                }
                None => 0,
            };
            *guard = Some((total, idle));
            pct
        } else {
            0
        };

        let (mem_used_gb, mem_total_gb, mem_percent) = read_memory();
        let aux = read_aux();

        let (net_rx_bps, net_tx_bps) = if let Some(ref a) = aux {
            let now = Instant::now();
            let mut guard = state.prev_net.lock().unwrap();
            let rates = match *guard {
                Some((prx, ptx, prev_at)) => {
                    let secs = now.duration_since(prev_at).as_secs_f64();
                    if secs > 0.1 {
                        let drx = a.rx_bytes.saturating_sub(prx) as f64 / secs;
                        let dtx = a.tx_bytes.saturating_sub(ptx) as f64 / secs;
                        (drx.round() as u64, dtx.round() as u64)
                    } else {
                        (0, 0)
                    }
                }
                None => (0, 0),
            };
            *guard = Some((a.rx_bytes, a.tx_bytes, now));
            rates
        } else {
            (0, 0)
        };

        SystemStats {
            cpu_percent,
            mem_used_gb,
            mem_total_gb,
            mem_percent,
            battery_percent: aux.as_ref().and_then(|a| a.battery_percent),
            battery_charging: aux.as_ref().map(|a| a.battery_charging).unwrap_or(false),
            volume_percent: aux.as_ref().and_then(|a| a.volume_percent),
            volume_muted: aux.as_ref().map(|a| a.volume_muted).unwrap_or(false),
            net_rx_bps,
            net_tx_bps,
        }
    }

    pub fn set_volume(percent: u8) -> Result<(), String> {
        let f = (percent.min(100) as f32) / 100.0;
        let script = format!("{AUDIO_TYPE}\n[CoucouAudio]::SetVol([float]{f:.2})");
        if platform::run_powershell(&script).is_some() {
            Ok(())
        } else {
            Err("Failed to set Windows volume".into())
        }
    }

    pub fn toggle_mute() -> Result<(), String> {
        let script = format!("{AUDIO_TYPE}\n[CoucouAudio]::ToggleMute()");
        if platform::run_powershell(&script).is_some() {
            Ok(())
        } else {
            Err("Failed to toggle Windows mute".into())
        }
    }
}

pub fn collect(state: &SystemState) -> SystemStats {
    imp::collect(state)
}

pub fn set_volume(percent: u8) -> Result<(), String> {
    imp::set_volume(percent)
}

pub fn toggle_mute() -> Result<(), String> {
    imp::toggle_mute()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn parses_wpctl_volume_lines() {
        assert_eq!(imp::parse_wpctl_volume("Volume: 0.65\n"), (Some(65), false));
        assert_eq!(
            imp::parse_wpctl_volume("Volume: 0.40 [MUTED]\n"),
            (Some(40), true)
        );
        assert_eq!(imp::parse_wpctl_volume("Volume: 1.25\n"), (Some(100), false));
    }

    #[test]
    fn parses_proc_net_dev_sample() {
        let sample = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo: 9999999    100    0    0    0     0          0         0  9999999    100    0    0    0     0       0          0
 wlan0:   12000     10    0    0    0     0          0         0     4000      8    0    0    0     0       0          0
  eth0:    3000      5    0    0    0     0          0         0     1000      2    0    0    0     0       0          0
";
        assert_eq!(imp::parse_proc_net_dev(sample), (15000, 5000));
    }
}
