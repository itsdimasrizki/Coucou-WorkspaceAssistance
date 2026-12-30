// Coucou — minimalist helper navbar for Linux GNOME.

mod clipboard;
mod island;
mod launcher;
mod log;
mod media;
mod platform;
mod settings;
mod storage;
mod sysinfo;
mod tray;

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

use clipboard::{ClipItem, ClipboardState};
use island::ScreenInfo;
use media::MediaState;
use settings::Settings;
use storage::{DirListing, NoteItem, QuickDir};
use sysinfo::{SystemState, SystemStats};

pub struct Shared {
    pub settings: Mutex<Settings>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootInfo {
    settings: Settings,
    screen: ScreenInfo,
    version: String,
    quick_dirs: Vec<QuickDir>,
    notes: Vec<NoteItem>,
    clipboard: Vec<ClipItem>,
}

#[tauri::command]
fn boot(app: AppHandle, shared: State<Shared>, clip: State<ClipboardState>) -> BootInfo {
    let settings = shared.settings.lock().unwrap().clone();
    let screen = island::screen_info(&app, &settings.screen);
    BootInfo {
        settings,
        screen,
        version: env!("CARGO_PKG_VERSION").to_string(),
        quick_dirs: storage::quick_dirs(),
        notes: storage::notes_load(),
        clipboard: clipboard::load(&clip),
    }
}

#[tauri::command]
fn save_settings(app: AppHandle, shared: State<Shared>, settings: Settings) {
    let (geometry_changed, autostart_changed) = {
        let mut current = shared.settings.lock().unwrap();
        let geometry_changed =
            current.screen != settings.screen || (current.top_offset - settings.top_offset).abs() > 0.1;
        let autostart_changed = current.autostart != settings.autostart;
        *current = settings.clone();
        (geometry_changed, autostart_changed)
    };
    if let Err(err) = settings::save(&settings) {
        log::line(format!("could not save settings: {err}"));
    }
    if autostart_changed {
        let manager = app.autolaunch();
        let res = if settings.autostart {
            manager.enable()
        } else {
            manager.disable()
        };
        if let Err(err) = res {
            log::line(format!("autostart failed: {err}"));
        }
    }
    if geometry_changed {
        island::apply_geometry(&app, &settings.screen, settings.top_offset);
    }
    let _ = app.emit_to(island::WINDOW_LABEL, "settings-changed", settings);
}

#[tauri::command]
fn set_island_rect(app: AppHandle, x: f64, y: f64, width: f64, height: f64) {
    island::set_rect(&app, x, y, width, height);
}

#[tauri::command]
fn focus_window(app: AppHandle, focused: bool) {
    let Some(win) = island::window(&app) else { return };
    platform::set_activating(&win, focused);
    if focused {
        let _ = win.set_focus();
    }
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn open_url(url: String) {
    if url.starts_with("http://") || url.starts_with("https://") {
        platform::open_url(&url);
    }
}

#[tauri::command]
fn open_path(path: String) {
    let p = std::path::Path::new(&path);
    if p.exists() {
        platform::open_url(&path);
    }
}

#[tauri::command]
fn reveal_path(path: String) {
    platform::reveal_folder(&path);
}

#[tauri::command]
fn copy_files(app: AppHandle, paths: Vec<String>) -> Result<(), String> {
    platform::copy_files_to_clipboard(&app, paths)
}

#[tauri::command]
fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    platform::copy_text_to_clipboard(&app, text)
}

#[tauri::command]
fn clipboard_remove(clip: State<ClipboardState>, id: String) -> Vec<ClipItem> {
    clipboard::remove(&clip, &id)
}

#[tauri::command]
fn clipboard_clear(clip: State<ClipboardState>) -> Vec<ClipItem> {
    clipboard::clear(&clip)
}

#[tauri::command]
fn media_status() -> MediaState {
    media::status()
}

#[tauri::command]
fn media_control(action: String) -> Result<(), String> {
    media::control(&action)
}

#[tauri::command]
fn media_seek(position_us: i64) -> Result<(), String> {
    media::seek(position_us)
}

#[tauri::command]
fn system_stats(sys: State<SystemState>) -> SystemStats {
    sysinfo::collect(&sys)
}

#[tauri::command]
fn set_volume(percent: u8) -> Result<(), String> {
    sysinfo::set_volume(percent)
}

#[tauri::command]
fn toggle_mute() -> Result<(), String> {
    sysinfo::toggle_mute()
}

#[tauri::command]
fn list_dir(path: Option<String>, show_hidden: bool) -> Result<DirListing, String> {
    storage::list_dir(path, show_hidden)
}

#[tauri::command]
fn quick_dirs() -> Vec<QuickDir> {
    storage::quick_dirs()
}

#[tauri::command]
fn notes_load() -> Vec<NoteItem> {
    storage::notes_load()
}

#[tauri::command]
fn notes_save(notes: Vec<NoteItem>) -> Result<(), String> {
    storage::notes_save(notes)
}

#[tauri::command]
fn launch_item(kind: String, target: String) -> Result<(), String> {
    launcher::launch_item(&kind, &target)
}

#[tauri::command]
fn search_in_brave(query: String) -> Result<(), String> {
    launcher::search_in_brave(&query)
}

pub fn run() {
    platform::prepare_environment();
    let loaded = settings::load();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let cmd = if argv.iter().any(|a| a == "--settings") {
                "settings"
            } else {
                "toggle"
            };
            let _ = app.emit_to(island::WINDOW_LABEL, "tray", cmd.to_string());
        }))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .manage(Shared {
            settings: Mutex::new(loaded.clone()),
        })
        .manage(SystemState::default())
        .manage(ClipboardState::default())
        .invoke_handler(tauri::generate_handler![
            boot,
            save_settings,
            set_island_rect,
            focus_window,
            quit_app,
            open_url,
            open_path,
            reveal_path,
            copy_files,
            copy_text,
            clipboard_remove,
            clipboard_clear,
            media_status,
            media_control,
            media_seek,
            system_stats,
            set_volume,
            toggle_mute,
            list_dir,
            quick_dirs,
            notes_load,
            notes_save,
            launch_item,
            search_in_brave,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::build(&handle)?;

            if let Some(win) = island::window(&handle) {
                platform::make_non_activating(&win);
                island::apply_geometry(&handle, &loaded.screen, loaded.top_offset);
                platform::set_input_region(&win, Some((0.0, 0.0, 0.0, 0.0)));
                let _ = win.show();
            }

            clipboard::start_watcher(handle.clone());
            island::start_cursor_poll(handle);
            log::line(format!("--- Coucou {} started ---", env!("CARGO_PKG_VERSION")));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Coucou");
}
