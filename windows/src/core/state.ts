// Reactive central state for the helper navbar.

import type { ClipItem, DirListing, MediaState, NoteItem, QuickDir, Settings, SystemStats } from "./bridge";

export type TabId = "home" | "files" | "clip" | "notes" | "launcher" | "settings";
export type PillMode = "handle" | "compact" | "peek" | "expanded";

export const DEFAULT_SETTINGS: Settings = {
  screen: "primary",
  topOffset: 32,
  autoCloseSeconds: 1.8,
  autostart: false,
  launchers: [
    { id: "files", name: "Files", kind: "folder", target: "~" },
    { id: "terminal", name: "Terminal", kind: "app", target: "terminal" },
    { id: "vscode", name: "VS Code", kind: "app", target: "code" },
    { id: "browser", name: "Browser", kind: "url", target: "https://www.google.com" },
  ],
};

export const EMPTY_MEDIA: MediaState = {
  available: false,
  player: "",
  status: "Stopped",
  title: "",
  artist: "",
  artUrl: null,
  positionUs: 0,
  lengthUs: 0,
  canSeek: false,
};

export const EMPTY_SYSTEM: SystemStats = {
  cpuPercent: 0,
  memUsedGb: 0,
  memTotalGb: 0,
  memPercent: 0,
  batteryPercent: null,
  batteryCharging: false,
  volumePercent: null,
  volumeMuted: false,
  netRxBps: 0,
  netTxBps: 0,
};

type Listener = () => void;

class Store {
  mode: PillMode = "handle";
  pinned = false;
  activeTab: TabId = "home";
  dragOver = false;
  inputFocused = false;
  version = "0.2.0";

  settings: Settings = { ...DEFAULT_SETTINGS, launchers: [...DEFAULT_SETTINGS.launchers] };
  media: MediaState = { ...EMPTY_MEDIA };
  mediaSyncedAt = Date.now();
  system: SystemStats = { ...EMPTY_SYSTEM };
  quickDirs: QuickDir[] = [];
  currentDir: DirListing | null = null;
  showHidden = false;
  dirFilter = "";
  clipboard: ClipItem[] = [];
  notes: NoteItem[] = [];
  selectedNoteId: string | null = null;

  toast: string | null = null;
  private toastTimer: number | null = null;
  private listeners = new Set<Listener>();

  subscribe(fn: Listener): () => void {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  emit() {
    for (const fn of this.listeners) fn();
  }

  showToast(message: string) {
    this.toast = message;
    if (this.toastTimer != null) window.clearTimeout(this.toastTimer);
    this.toastTimer = window.setTimeout(() => {
      this.toastTimer = null;
      this.toast = null;
      this.emit();
    }, 1800);
    this.emit();
  }

  ensureSelectedNote() {
    if (this.notes.length === 0) {
      this.selectedNoteId = null;
      return;
    }
    if (!this.selectedNoteId || !this.notes.some((n) => n.id === this.selectedNoteId)) {
      this.selectedNoteId = this.notes[0].id;
    }
  }
}

export const State = new Store();
