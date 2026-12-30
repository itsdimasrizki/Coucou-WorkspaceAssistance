// Single overlay window geometry and click-through management (Linux input region / Windows 60 Hz cursor poll).

use serde::Serialize;
use tauri::{AppHandle, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::platform;

pub const WINDOW_LABEL: &str = "island";
pub const PANEL_W: f64 = 540.0;
pub const PANEL_H: f64 = 360.0;

#[derive(Serialize, Clone)]
pub struct ScreenInfo {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}

#[cfg(target_os = "windows")]
#[derive(Clone, Copy, Default)]
struct IslandRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[cfg(target_os = "windows")]
static ISLAND_RECT: std::sync::Mutex<IslandRect> = std::sync::Mutex::new(IslandRect {
    x: 0.0,
    y: 0.0,
    w: 96.0,
    h: 5.0,
});

pub fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(WINDOW_LABEL)
}

fn target_monitor(app: &AppHandle, _pref: &str) -> Option<Monitor> {
    app.primary_monitor()
        .ok()
        .flatten()
        .or_else(|| app.available_monitors().ok()?.into_iter().next())
}

pub fn screen_info(app: &AppHandle, pref: &str) -> ScreenInfo {
    match target_monitor(app, pref) {
        Some(m) => {
            let scale = m.scale_factor();
            let p = m.position();
            let s = m.size();
            ScreenInfo {
                x: p.x as f64 / scale,
                y: p.y as f64 / scale,
                width: s.width as f64 / scale,
                height: s.height as f64 / scale,
                scale,
            }
        }
        None => ScreenInfo {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
            scale: 1.0,
        },
    }
}

pub fn apply_geometry(app: &AppHandle, pref: &str, top_offset: f64) {
    let Some(win) = window(app) else { return };
    let Some(m) = target_monitor(app, pref) else { return };

    let scale = m.scale_factor();
    let mp = *m.position();
    let ms = *m.size();

    let pw = (PANEL_W * scale).round() as u32;
    let ph = (PANEL_H * scale).round() as u32;
    let _ = win.set_size(PhysicalSize::new(pw, ph));

    if platform::is_layer_surface() {
        platform::set_layer_top_margin(&win, top_offset);
        return;
    }

    let x = mp.x + ((ms.width as i32 - pw as i32) / 2);
    let y = mp.y + (top_offset.max(0.0) * scale).round() as i32;
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

pub fn set_rect(app: &AppHandle, x: f64, y: f64, w: f64, h: f64) {
    let pad_x = 3.0;
    let pad_bottom = if h <= 10.0 { 1.0 } else { 3.0 };
    let rx = (x - pad_x).clamp(0.0, PANEL_W);
    let ry = y.clamp(0.0, PANEL_H);
    let rw = (w + pad_x * 2.0).min(PANEL_W - rx).max(0.0);
    let rh = (h + pad_bottom).min(PANEL_H - ry).max(0.0);

    #[cfg(target_os = "windows")]
    {
        *ISLAND_RECT.lock().unwrap() = IslandRect {
            x: rx,
            y: ry,
            w: rw,
            h: rh,
        };
    }

    let Some(win) = window(app) else { return };
    if w <= 0.0 || h <= 0.0 {
        platform::set_input_region(&win, Some((0.0, 0.0, 0.0, 0.0)));
        return;
    }
    platform::set_input_region(&win, Some((rx, ry, rw, rh)));
}

#[cfg(target_os = "windows")]
pub fn start_cursor_poll(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last_ignoring: Option<bool> = None;
        let mut was_down = false;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(16));
            let Some(win) = window(&app) else { continue };
            let down = platform::left_button_down();
            if down && !was_down {
                platform::unblock_webview_drops(&app);
            }
            was_down = down;

            let Some((cx, cy)) = platform::cursor_physical() else {
                continue;
            };
            let (Ok(pos), Ok(scale)) = (win.outer_position(), win.scale_factor()) else {
                continue;
            };
            let lx = (cx - pos.x as f64) / scale;
            let ly = (cy - pos.y as f64) / scale;
            let rect = *ISLAND_RECT.lock().unwrap();
            let inside = lx >= rect.x && lx <= rect.x + rect.w && ly >= rect.y && ly <= rect.y + rect.h;
            let ignore = !inside && !down;
            if last_ignoring != Some(ignore) {
                let _ = win.set_ignore_cursor_events(ignore);
                last_ignoring = Some(ignore);
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn start_cursor_poll(_app: AppHandle) {}
