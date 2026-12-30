// Linux backend: XDG directories, xdg-open, GTK clipboard (text & files),
// gtk-layer-shell (wlroots/KDE/COSMIC) and XWayland always-on-top click-through (GNOME).

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use tauri::{AppHandle, WebviewWindow};

pub struct LocalTime {
    pub year: u32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

// ── Directories & time ────────────────────────────────────────────────────────

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home_dir().join(fallback))
}

/// ~/.config/coucou
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("coucou")
}

/// ~/.local/share/coucou
pub fn local_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("coucou")
}

pub fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

pub fn local_time() -> LocalTime {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        libc::localtime_r(&now, &mut tm);
    }
    LocalTime {
        year: (tm.tm_year + 1900) as u32,
        month: (tm.tm_mon + 1) as u32,
        day: tm.tm_mday as u32,
        hour: tm.tm_hour as u32,
        minute: tm.tm_min as u32,
        second: tm.tm_sec as u32,
    }
}

// ── Environment ───────────────────────────────────────────────────────────────

pub fn prepare_environment() {
    // GNOME Wayland has no gtk-layer-shell. Running via XWayland allows exact
    // top-center positioning, always-on-top, and input-region click-through.
    if std::env::var_os("GDK_BACKEND").is_none()
        && std::env::var_os("DISPLAY").is_some()
        && std::env::var("XDG_SESSION_TYPE")
            .map(|t| t == "wayland")
            .unwrap_or(false)
        && is_gnome()
        && std::env::var("COUCOU_X11").map(|v| v != "0").unwrap_or(true)
    {
        std::env::set_var("GDK_BACKEND", "x11");
    }

    if std::env::var_os("APPIMAGE").is_none() || std::env::var_os("GST_REGISTRY").is_some() {
        return;
    }
    let cache = xdg("XDG_CACHE_HOME", ".cache").join("coucou");
    if std::fs::create_dir_all(&cache).is_ok() {
        std::env::set_var("GST_REGISTRY", cache.join("gstreamer-registry.bin"));
    }
}

pub fn is_gnome() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .map(|d| d.to_uppercase().contains("GNOME"))
        .unwrap_or(false)
}

pub fn is_layer_surface() -> bool {
    LAYER_SURFACE.load(Ordering::Relaxed)
}

/// Logical pixels below the top screen edge (defaults to 32 on GNOME non-layer-shell).
pub fn default_top_inset() -> f64 {
    if let Some(v) = std::env::var("COUCOU_TOP_OFFSET")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
    {
        return v.max(0.0);
    }
    if !LAYER_SURFACE.load(Ordering::Relaxed) && is_gnome() {
        32.0
    } else {
        0.0
    }
}

// ── Launch helpers ────────────────────────────────────────────────────────────

pub fn open_url(url: &str) {
    let _ = Command::new("xdg-open").arg(url).spawn();
}

pub fn reveal_folder(path: &str) {
    let p = Path::new(path);
    if p.is_dir() {
        let _ = Command::new("xdg-open").arg(p).spawn();
        return;
    }
    if find_on_path("nautilus").is_some() {
        let _ = Command::new("nautilus").arg("--select").arg(p).spawn();
        return;
    }
    if let Some(parent) = p.parent() {
        let _ = Command::new("xdg-open").arg(parent).spawn();
    }
}

pub fn find_on_path(stem: &str) -> Option<PathBuf> {
    let dirs = std::env::var_os("PATH")?;
    std::env::split_paths(&dirs)
        .map(|dir| dir.join(stem))
        .find(|p| {
            std::fs::metadata(p)
                .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        })
}

// ── Clipboard ─────────────────────────────────────────────────────────────────

fn percent_encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len() + 8);
    for b in path.bytes() {
        match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~'
            | b'/' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn copy_text_to_clipboard(app: &AppHandle, text: String) -> Result<(), String> {
    app.run_on_main_thread(move || {
        let clipboard = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
        clipboard.set_text(&text);
        clipboard.store();
    })
    .map_err(|e| format!("Clipboard dispatch failed: {e}"))
}

pub fn copy_files_to_clipboard(app: &AppHandle, paths: Vec<String>) -> Result<(), String> {
    if paths.is_empty() {
        return Err("No paths to copy".into());
    }
    let uris: Vec<String> = paths
        .iter()
        .map(|p| format!("file://{}", percent_encode_path(p)))
        .collect();
    let gnome_payload = format!("copy\n{}", uris.join("\n"));
    let uri_list_payload = format!("{}\r\n", uris.join("\r\n"));
    let text_payload = paths.join("\n");

    app.run_on_main_thread(move || {
        let clipboard = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
        let targets = [
            gtk::TargetEntry::new("x-special/gnome-copied-files", gtk::TargetFlags::empty(), 0),
            gtk::TargetEntry::new("text/uri-list", gtk::TargetFlags::empty(), 1),
            gtk::TargetEntry::new("UTF8_STRING", gtk::TargetFlags::empty(), 2),
        ];
        clipboard.set_with_data(&targets, move |_, selection, info| match info {
            0 => {
                let atom = gtk::gdk::Atom::intern("x-special/gnome-copied-files");
                selection.set(&atom, 8, gnome_payload.as_bytes());
            }
            1 => {
                let atom = gtk::gdk::Atom::intern("text/uri-list");
                selection.set(&atom, 8, uri_list_payload.as_bytes());
            }
            _ => {
                let atom = gtk::gdk::Atom::intern("UTF8_STRING");
                selection.set(&atom, 8, text_payload.as_bytes());
            }
        });
    })
    .map_err(|e| format!("Clipboard dispatch failed: {e}"))
}

// ── Island window ─────────────────────────────────────────────────────────────

mod layer {
    use gtk::ffi::GtkWindow;
    use std::os::raw::{c_char, c_int};

    pub const LAYER_OVERLAY: c_int = 3;
    pub const EDGE_TOP: c_int = 2;
    pub const KEYBOARD_NONE: c_int = 0;
    pub const KEYBOARD_ON_DEMAND: c_int = 2;

    #[link(name = "gtk-layer-shell")]
    extern "C" {
        pub fn gtk_layer_is_supported() -> c_int;
        pub fn gtk_layer_init_for_window(window: *mut GtkWindow);
        pub fn gtk_layer_set_namespace(window: *mut GtkWindow, name_space: *const c_char);
        pub fn gtk_layer_set_layer(window: *mut GtkWindow, layer: c_int);
        pub fn gtk_layer_set_anchor(window: *mut GtkWindow, edge: c_int, anchor: c_int);
        pub fn gtk_layer_set_exclusive_zone(window: *mut GtkWindow, zone: c_int);
        pub fn gtk_layer_set_keyboard_mode(window: *mut GtkWindow, mode: c_int);
        pub fn gtk_layer_set_margin(window: *mut GtkWindow, edge: c_int, margin_px: c_int);
    }
}

static LAYER_SURFACE: AtomicBool = AtomicBool::new(false);

type Region = Option<(f64, f64, f64, f64)>;
static INPUT_REGION: Mutex<Region> = Mutex::new(Some((0.0, 0.0, 0.0, 0.0)));

fn gtk_window_ptr(win: &gtk::ApplicationWindow) -> *mut gtk::ffi::GtkWindow {
    let w: &gtk::Window = win.upcast_ref();
    w.to_glib_none().0
}

pub fn make_non_activating(win: &WebviewWindow) {
    let Ok(gw) = win.gtk_window() else { return };
    let wanted = std::env::var("COUCOU_LAYER_SHELL")
        .map(|v| v != "0")
        .unwrap_or(true);
    let supported = unsafe { layer::gtk_layer_is_supported() } != 0;

    if !wanted || !supported || gw.is_realized() {
        let why = if !wanted {
            "COUCOU_LAYER_SHELL=0"
        } else if supported {
            "window already shown"
        } else {
            "compositor has no layer-shell"
        };
        crate::log::line(format!("island is a regular window ({why})"));
        gw.set_accept_focus(false);
        // Re-apply input region on map for regular XWayland windows too (fixes click-through).
        gw.connect_map_event(move |w, _| {
            apply_input_region(w, *INPUT_REGION.lock().unwrap());
            gtk::glib::Propagation::Proceed
        });
        return;
    }

    gw.set_titlebar(None::<&gtk::Widget>);
    let ptr = gtk_window_ptr(&gw);
    unsafe {
        layer::gtk_layer_init_for_window(ptr);
        layer::gtk_layer_set_namespace(ptr, c"coucou".as_ptr());
        layer::gtk_layer_set_layer(ptr, layer::LAYER_OVERLAY);
        layer::gtk_layer_set_anchor(ptr, layer::EDGE_TOP, 1);
        layer::gtk_layer_set_exclusive_zone(ptr, -1);
        layer::gtk_layer_set_keyboard_mode(ptr, layer::KEYBOARD_NONE);
    }

    let remapped = std::cell::Cell::new(false);
    gw.connect_map_event(move |w, _| {
        apply_input_region(w, *INPUT_REGION.lock().unwrap());
        if !remapped.replace(true) {
            let w = w.clone();
            gtk::glib::idle_add_local_once(move || {
                w.hide();
                w.show_all();
                apply_input_region(&w, *INPUT_REGION.lock().unwrap());
            });
        }
        gtk::glib::Propagation::Proceed
    });

    LAYER_SURFACE.store(true, Ordering::Relaxed);
    crate::log::line("island is a layer-shell overlay");
}

pub fn set_layer_top_margin(win: &WebviewWindow, top_offset: f64) {
    if !LAYER_SURFACE.load(Ordering::Relaxed) {
        return;
    }
    let Ok(gw) = win.gtk_window() else { return };
    unsafe {
        layer::gtk_layer_set_margin(
            gtk_window_ptr(&gw),
            layer::EDGE_TOP,
            top_offset.round().max(0.0) as i32,
        );
    }
}

pub fn set_activating(win: &WebviewWindow, activating: bool) {
    let Ok(gw) = win.gtk_window() else { return };
    gw.set_accept_focus(activating);
    if LAYER_SURFACE.load(Ordering::Relaxed) {
        let mode = if activating {
            layer::KEYBOARD_ON_DEMAND
        } else {
            layer::KEYBOARD_NONE
        };
        unsafe { layer::gtk_layer_set_keyboard_mode(gtk_window_ptr(&gw), mode) };
    }
}

pub fn set_input_region(win: &WebviewWindow, rect: Region) {
    *INPUT_REGION.lock().unwrap() = rect;
    let Ok(gw) = win.gtk_window() else { return };
    apply_input_region(&gw, rect);
}

fn apply_input_region(gw: &impl IsA<gtk::Widget>, rect: Region) {
    match rect {
        None => gw.input_shape_combine_region(None),
        Some((x, y, w, h)) => {
            let Some(gdk_window) = gw.window() else { return };
            let region = gtk::cairo::Region::create_rectangle(&gtk::cairo::RectangleInt::new(
                x.floor() as i32,
                y.floor() as i32,
                w.ceil().max(0.0) as i32,
                h.ceil().max(0.0) as i32,
            ));
            gdk_window.input_shape_combine_region(&region, 0, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_file_paths_for_uris() {
        assert_eq!(
            percent_encode_path("/home/user/My Notes/file #1.pdf"),
            "/home/user/My%20Notes/file%20%231.pdf"
        );
    }

    #[test]
    fn private_dirs_are_closed_to_everyone_else() {
        use std::os::unix::fs::MetadataExt;
        let dir = std::env::temp_dir().join(format!("coucou-priv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        ensure_private_dir(&dir).unwrap();
        assert_eq!(std::fs::metadata(&dir).unwrap().mode() & 0o777, 0o700);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
