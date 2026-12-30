// Lightweight Linux system monitor (CPU, RAM, battery, network speed, volume).

use serde::Serialize;
use std::path::Path;
use std::process::Command;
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
            total_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        }
    }
    if total_kb == 0 {
        return (0.0, 0.0, 0);
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    let total_gb = (total_kb as f64 / 1_048_576.0 * 10.0).round() / 10.0;
    let used_gb = (used_kb as f64 / 1_048_576.0 * 10.0).round() / 10.0;
    let pct = ((used_kb as f64 / total_kb as f64) * 100.0).round().clamp(0.0, 100.0) as u8;
    (used_gb, total_gb, pct)
}

fn parse_proc_net_dev(content: &str) -> (u64, u64) {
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

fn parse_wpctl_volume(output: &str) -> (Option<u8>, bool) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wpctl_volume_lines() {
        assert_eq!(parse_wpctl_volume("Volume: 0.65\n"), (Some(65), false));
        assert_eq!(parse_wpctl_volume("Volume: 0.40 [MUTED]\n"), (Some(40), true));
        assert_eq!(parse_wpctl_volume("Volume: 1.25\n"), (Some(100), false));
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
        assert_eq!(parse_proc_net_dev(sample), (15000, 5000));
    }
}
