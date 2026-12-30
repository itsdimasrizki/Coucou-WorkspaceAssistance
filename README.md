<div align="center">

<img src="windows/src-tauri/icons/128x128.png" width="88" alt="Coucou icon">

# Coucou

**Minimalist Apple Dynamic Island-style helper navbar for Linux (GNOME) and Windows 10/11.**

Lives as a tiny `5px` auto-hide handle right below your top bar — never blocks browser tabs — and glides open for media controls, quick web search, live system stats, directory browsing, clipboard history, notes, and app launching.

![Version](https://img.shields.io/badge/version-0.2.0-0A84FF)
![Linux GNOME](https://img.shields.io/badge/Linux-GNOME%20%7C%20deb-FCC624?logo=linux&logoColor=black)
![Windows 10/11](https://img.shields.io/badge/Windows-10%2F11%20%7C%20NSIS-0078D4?logo=windows&logoColor=white)
![Tauri 2](https://img.shields.io/badge/Tauri-2-FFC131?logo=tauri&logoColor=black)
![Rust](https://img.shields.io/badge/Rust-backend-000?logo=rust)
![License: MIT](https://img.shields.io/badge/license-MIT-green)

</div>

---

## Features (v0.2.0)

- **Auto-Hide `5px` Top Handle** — Sits flush under GNOME's top bar (`96×5px`) so it never covers Brave/Chrome tabs. When media is playing, the indicator glows green subtly.
- **Hover Peek Media Card** — Hovering the handle while media is playing glides open a sleek preview card with:
  - Album art / video thumbnail & player name
  - Live seekable progress bar with elapsed & total duration
  - **Previous / Play-Pause / Stop / Next** controls
  - **Linux (MPRIS via `busctl`)**: works automatically with **Brave**, Spotify, YouTube, YouTube Music, VLC, and other players
  - **Windows (SMTC via WinRT)**: works automatically with **Google Chrome**, Edge, Brave, Spotify, VLC, and other players
- **Compact Pill (when idle)** — Hovering the handle with no active media shows the live clock (`HH:MM`) plus mini `CPU` / `RAM` readouts.
- **Quick Web Search** — Input bar at the top of **Home**: type keywords (Google Search) or a URL/domain (`youtube.com`, `localhost:3000`, `https://...`) and press `Enter` or **Send** to open a new tab directly in **Brave** (Linux) or **Google Chrome** (Windows).
- **Live System Monitor (`Home`)** — Real-time **CPU %**, **RAM**, **Battery % & charging state**, **Internet Speed (`↓ / ↑`)**, and an interactive **Volume / Mute** slider (`wpctl`/`pactl` on Linux, CoreAudio on Windows).
- **Built-in Directory Browser (`Files`)** — Browse `~/` (`$HOME` on Linux, `%USERPROFILE%` on Windows) without opening a separate file manager:
  - Quick-jump pills (`Home`, `Desktop`, `Downloads`, `Documents`, `Pictures`, `Projects`)
  - Up/Parent button, clickable path copy, real-time filter, and dotfiles toggle
  - Click folder to navigate, click file to open, or **Copy** (`Ctrl+V` directly in Nautilus/Explorer/browser), **Open**, and **Reveal**
  - Drag & drop a folder or file onto the pill to jump straight to that folder
- **Clipboard History (`Clip`)** — Automatically captures the last **25 copied text entries** locally with search filter, 1-click re-copy, per-item delete, and **Clear**.
- **Multi-Note Scratchpad (`Notes`)** — Create, switch, auto-save, copy, and delete multiple short notes.
- **Quick Launcher (`Launcher`)** — 2-column grid of app, folder, and URL shortcuts (presets: `Files`, `Terminal`, `VS Code`, `Browser`), fully customizable in Settings.
- **Inline Settings** — Accessible via the gear icon inside the pill or system tray: edit launcher shortcuts, **Top offset (px)**, **Auto-collapse delay**, **Monitor**, and **Launch at startup**.

---

## Controls

| Action | Result |
|---|---|
| Hover the top `5px` handle | Opens **Media Peek** (if media active) or **Compact Pill** (if idle) |
| Click the handle / pill (or run `coucou --toggle`) | Expands / collapses the full navbar |
| Drag a file or folder onto the pill | Opens the folder (or parent folder) in **Files** |
| Move cursor away / press `Esc` | Auto-hides back to the `5px` handle (unless pinned) |
| Click **Pin** icon | Keeps the navbar open |
| System tray icon | `Toggle Bar`, `Settings`, `Quit` |

---

## Installation

### Linux (Ubuntu / Debian / GNOME)

#### Option 1 — Install the pre-built `.deb` package
```bash
sudo apt remove -y coucou   # if upgrading from an older version
sudo dpkg -i windows/release/Coucou-Linux-0.2.0-amd64.deb
coucou >/dev/null 2>&1 &
```

#### Option 2 — Build from source
Prerequisites: Node.js, Rust, and Tauri GTK/WebKitGTK dependencies (`libwebkit2gtk-4.1-dev`, `libgtk-layer-shell-dev`, `libayatana-appindicator3-dev`).

```bash
cd windows
npm install
npm run tauri dev                     # run in dev mode
npm run tauri build -- --bundles deb  # build .deb installer
```

#### Optional: GNOME Keyboard Shortcut
Open **Settings → Keyboard → View and Customize Shortcuts → Custom Shortcuts**, add a new shortcut:
- **Name**: `Toggle Coucou`
- **Command**: `coucou --toggle`
- **Shortcut**: your preferred key combo (e.g. `Super+Space` or `Alt+D`)

#### Browser Media Notes (Linux)
- **Brave / Chrome**: MPRIS works out of the box on `.deb` installs. Ensure `brave://flags/#hardware-media-key-handling` (or `chrome://flags/#hardware-media-key-handling`) is not set to **Disabled**.
- **Top Offset**: defaults to `32px` on GNOME so the handle sits right below GNOME's top bar. You can fine-tune it inside **Settings → Top offset (px)** or with the `COUCOU_TOP_OFFSET` environment variable.

---

### Windows 10/11

> **Note:** The Windows `.exe` installer must be built on Windows (or via GitHub Actions) because Tauri Windows requires MSVC and WebView2.

#### Option 1 — Build from source on Windows
Prerequisites:
- [Node.js](https://nodejs.org/) (LTS)
- [Rust](https://rustup.rs/) (MSVC toolchain) + Visual Studio Build Tools (`Desktop development with C++`)
- Microsoft Edge WebView2 Runtime (built into Windows 11 and most Windows 10 systems)

```powershell
cd windows
npm install
npm run tauri build
```

The installer is generated at:
```
windows\target\release\bundle\nsis\Coucou_0.2.0_x64-setup.exe
```

Double-click to install (per-user, no admin required). Because the installer is not code-signed, Windows SmartScreen may show a warning — click **More info → Run anyway**.

#### Option 2 — Build via GitHub Actions
Push this repository to GitHub, open **Actions → Windows → Run workflow**, wait for the build to finish, then download the `Coucou-Windows-setup` artifact (NSIS `.exe` installer) or `Coucou-Windows-portable` (`coucou.exe`).

#### Chrome Media & Search on Windows
- **Google Chrome** (plus Edge, Brave, Spotify, VLC) automatically exposes **SMTC** sessions to Coucou — artwork, seekable progress bar, Play/Pause, Stop, Next, and Previous work out of the box.
- The **Quick Search** bar opens new tabs directly in **Google Chrome** (falling back to your default browser if Chrome isn't installed).

---

## Privacy & Local Storage

- **Zero telemetry** — Coucou makes no background network requests and sends no data anywhere.
- All data stays locally on your machine:
  - **Linux**: `~/.config/coucou/` (`settings.json`, `notes.json`, `clipboard.json`) and `~/.local/share/coucou/coucou.log`
  - **Windows**: `%APPDATA%\Coucou\` (`settings.json`, `notes.json`, `clipboard.json`) and `%LOCALAPPDATA%\Coucou\coucou.log`

---

## Repository Structure

- `windows/` — Tauri 2 + Rust + TypeScript helper navbar (**Linux & Windows**, v0.2.0)
- `windows/release/` — Pre-built Linux `.deb` release package
- `.github/workflows/windows.yml` — GitHub Actions workflow to build the Windows `.exe` installer
- `NotchBuddy/` — Original upstream macOS SwiftUI app (untouched)

## License

MIT — see [LICENSE](LICENSE) and [LICENSE-ASSETS.md](LICENSE-ASSETS.md).
