<div align="center">

<img src="src-tauri/icons/128x128.png" width="88" alt="Coucou icon">

# Coucou — Desktop App (v0.2.0)

**Minimalist Apple Dynamic Island-style helper navbar for Linux (GNOME) and Windows 10/11.**

Built with **Tauri 2**, **Rust**, and **TypeScript**.

</div>

> For the full feature list, privacy details, and shortcuts, see the root [README.md](../README.md).

## Quick Start

### Linux (GNOME)
```bash
# Install pre-built .deb
sudo dpkg -i release/Coucou-Linux-0.2.0-amd64.deb
coucou >/dev/null 2>&1 &

# Or run/build from source
npm install
npm run tauri dev
npm run tauri build -- --bundles deb
```

### Windows 10/11
Requires Node.js, Rust (MSVC toolchain + C++ Build Tools), and WebView2 Runtime:
```powershell
npm install
npm run tauri build
```
Output installer: `target\release\bundle\nsis\Coucou_0.2.0_x64-setup.exe`.  
*(If SmartScreen warns about an unsigned installer, click **More info → Run anyway**.)*

Or trigger **Actions → Windows → Run workflow** on GitHub to build and download `Coucou-Windows-setup`.

## What's Inside

- `src-tauri/src/platform/linux.rs` — XWayland / `gtk-layer-shell` overlay, input region, GTK clipboard
- `src-tauri/src/platform/windows.rs` — Win32 overlay, 60 Hz click-through poll, Explorer reveal, PowerShell clipboard
- `src-tauri/src/media.rs` — MPRIS (`busctl`) on Linux (Brave/Spotify/VLC), SMTC (WinRT) on Windows (Chrome/Edge/Brave/Spotify)
- `src-tauri/src/sysinfo.rs` — CPU, RAM, battery, network speed (`↓ / ↑`), and volume/mute
- `src-tauri/src/storage.rs` — Directory browser (`list_dir`, `quick_dirs`) and multi-note storage
- `src-tauri/src/clipboard.rs` — Persistent clipboard history (max 25 entries)
- `src-tauri/src/launcher.rs` — App/folder/URL launcher and quick search (Brave on Linux, Chrome on Windows)
- `src/` — Dynamic Island UI (`handle` → `compact` / `peek` → `expanded`)
