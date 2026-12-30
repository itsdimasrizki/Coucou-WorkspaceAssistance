// Typed Tauri IPC bridge with safe no-op fallbacks for plain browser dev.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";

export const IS_TAURI =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!IS_TAURI) return null;
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    console.error(`[coucou] ${cmd} failed:`, err);
    return null;
  }
}

export interface LauncherItem {
  id: string;
  name: string;
  kind: "app" | "folder" | "url";
  target: string;
}

export interface Settings {
  screen: "primary" | "cursor";
  topOffset: number;
  autoCloseSeconds: number;
  autostart: boolean;
  launchers: LauncherItem[];
}

export interface MediaState {
  available: boolean;
  player: string;
  status: string;
  title: string;
  artist: string;
  artUrl: string | null;
  positionUs: number;
  lengthUs: number;
  canSeek: boolean;
}

export interface SystemStats {
  cpuPercent: number;
  memUsedGb: number;
  memTotalGb: number;
  memPercent: number;
  batteryPercent: number | null;
  batteryCharging: boolean;
  volumePercent: number | null;
  volumeMuted: boolean;
  netRxBps: number;
  netTxBps: number;
}

export interface ClipItem {
  id: string;
  text: string;
  timestamp: number;
}

export interface DirEntryItem {
  path: string;
  name: string;
  isDir: boolean;
  size: number;
}

export interface DirListing {
  path: string;
  displayPath: string;
  parent: string | null;
  entries: DirEntryItem[];
}

export interface QuickDir {
  name: string;
  path: string;
}

export interface NoteItem {
  id: string;
  title: string;
  content: string;
  updatedAt: number;
}

export interface BootInfo {
  settings: Settings;
  screen: { x: number; y: number; width: number; height: number; scale: number };
  version: string;
  quickDirs: QuickDir[];
  notes: NoteItem[];
  clipboard: ClipItem[];
}

export interface DragDropPayload {
  type: "enter" | "over" | "drop" | "leave";
  paths?: string[];
}

export const Bridge = {
  boot: () => call<BootInfo>("boot"),
  saveSettings: (settings: Settings) => call<void>("save_settings", { settings }),
  setIslandRect: (x: number, y: number, width: number, height: number) =>
    call<void>("set_island_rect", { x, y, width, height }),
  focusWindow: (focused: boolean) => call<void>("focus_window", { focused }),
  quit: () => call<void>("quit_app"),

  openUrl: (url: string) => call<void>("open_url", { url }),
  openPath: (path: string) => call<void>("open_path", { path }),
  revealPath: (path: string) => call<void>("reveal_path", { path }),
  copyFiles: (paths: string[]) => call<void>("copy_files", { paths }),
  copyText: (text: string) => call<void>("copy_text", { text }),
  clipboardRemove: (id: string) => call<ClipItem[]>("clipboard_remove", { id }),
  clipboardClear: () => call<ClipItem[]>("clipboard_clear"),

  mediaStatus: () => call<MediaState>("media_status"),
  mediaControl: (action: "play_pause" | "next" | "previous" | "stop") =>
    call<void>("media_control", { action }),
  mediaSeek: (positionUs: number) => call<void>("media_seek", { positionUs }),

  systemStats: () => call<SystemStats>("system_stats"),
  setVolume: (percent: number) => call<void>("set_volume", { percent }),
  toggleMute: () => call<void>("toggle_mute"),

  listDir: (path: string | null, showHidden: boolean) =>
    call<DirListing>("list_dir", { path, showHidden }),

  notesSave: (notes: NoteItem[]) => call<void>("notes_save", { notes }),

  launchItem: (kind: LauncherItem["kind"], target: string) =>
    call<void>("launch_item", { kind, target }),
  searchInBrave: (query: string) => call<void>("search_in_brave", { query }),
};

export async function onEvent<T>(name: string, handler: (payload: T) => void) {
  if (!IS_TAURI) return () => {};
  return listen<T>(name, (e) => handler(e.payload));
}

export async function onDragDrop(handler: (e: DragDropPayload) => void) {
  if (!IS_TAURI) return () => {};
  return getCurrentWebview().onDragDropEvent((event) => {
    handler(event.payload as DragDropPayload);
  });
}
