// Main Dynamic Island shell: flush 5px auto-hide top handle, hover preview
// (Media Peek or Compact Pill), click/shortcut full expansion, drag-drop to Files.

import { h, svg, clear } from "./core/dom";
import { ICONS } from "./core/icons";
import { Bridge, onDragDrop, onEvent, type ClipItem, type Settings } from "./core/bridge";
import { State, type TabId } from "./core/state";
import { buildCompact } from "./views/compact";
import { buildPeek } from "./views/peek";
import { buildHome, type ViewHost } from "./views/home";
import { buildFiles } from "./views/files";
import { buildClipboard } from "./views/clipboard";
import { buildNotes } from "./views/notes";
import { buildLauncher } from "./views/launcher";
import { buildSettings } from "./views/settings";

const TABS: { id: TabId; label: string; icon: string }[] = [
  { id: "home", label: "Home", icon: ICONS.home },
  { id: "files", label: "Files", icon: ICONS.folder },
  { id: "clip", label: "Clip", icon: ICONS.clipboard },
  { id: "notes", label: "Notes", icon: ICONS.notes },
  { id: "launcher", label: "Launcher", icon: ICONS.launcher },
];

export async function mountApp(root: HTMLElement) {
  const pill = h("div", { class: "pill handle-mode" });
  const handleEl = h("div", { class: "handle", title: "Hover to open Coucou" }, h("span", { class: "handle-bar" }));
  const expandedWrap = h("div", { class: "expanded-wrap" });
  const toastEl = h("div", { class: "toast" });

  let leaveTimer: number | null = null;
  let hoverTimer: number | null = null;
  let rectSyncTimer: number | null = null;

  function cancelLeaveTimer() {
    if (leaveTimer != null) {
      window.clearTimeout(leaveTimer);
      leaveTimer = null;
    }
  }

  function cancelHoverTimer() {
    if (hoverTimer != null) {
      window.clearTimeout(hoverTimer);
      hoverTimer = null;
    }
  }

  function pushRect() {
    const r = pill.getBoundingClientRect();
    void Bridge.setIslandRect(r.left, r.top, r.width, r.height);
  }

  function scheduleRectSync() {
    pushRect();
    if (rectSyncTimer != null) window.clearTimeout(rectSyncTimer);
    window.setTimeout(pushRect, 90);
    window.setTimeout(pushRect, 200);
    rectSyncTimer = window.setTimeout(() => {
      rectSyncTimer = null;
      pushRect();
    }, 340);
  }

  async function refreshMedia() {
    const m = await Bridge.mediaStatus();
    if (m) {
      State.media = m;
      State.mediaSyncedAt = Date.now();
      if (!m.available && State.mode === "peek") {
        State.mode = "compact";
      }
      State.emit();
    }
  }

  async function refreshSystem() {
    const s = await Bridge.systemStats();
    if (s) {
      State.system = s;
      State.emit();
    }
  }

  async function navigateDir(path: string | null) {
    const listing = await Bridge.listDir(path, State.showHidden);
    if (listing) {
      State.currentDir = listing;
      State.emit();
    } else if (path) {
      State.showToast("Cannot open folder");
    }
  }

  function expand(tab?: TabId) {
    cancelLeaveTimer();
    cancelHoverTimer();
    const wasExpanded = State.mode === "expanded";
    State.mode = "expanded";
    if (tab) State.activeTab = tab;
    if (!wasExpanded) {
      void refreshMedia();
      void refreshSystem();
    }
    if (State.activeTab === "files" && !State.currentDir) {
      void navigateDir(null);
    }
    State.emit();
    scheduleRectSync();
  }

  function collapseToHandle() {
    cancelLeaveTimer();
    cancelHoverTimer();
    if (document.activeElement instanceof HTMLElement) {
      document.activeElement.blur();
    }
    State.inputFocused = false;
    void Bridge.focusWindow(false);
    State.mode = "handle";
    State.emit();
    scheduleRectSync();
  }

  function toggle() {
    if (State.mode === "expanded") collapseToHandle();
    else expand();
  }

  // Clicking the thin handle opens full bar immediately too
  handleEl.addEventListener("click", () => expand());

  // Build views
  const compact = buildCompact(() => expand(), () => void refreshMedia());
  const peek = buildPeek(() => expand("home"), () => void refreshMedia());
  const homeView = buildHome(
    () => void refreshMedia(),
    () => void refreshSystem(),
    () => collapseToHandle(),
  );
  const views: Record<TabId, ViewHost> = {
    home: homeView,
    files: buildFiles(navigateDir),
    clip: buildClipboard(),
    notes: buildNotes(),
    launcher: buildLauncher(() => collapseToHandle()),
    settings: buildSettings(),
  };

  // Top tab bar
  const tabBtns = new Map<TabId, HTMLButtonElement>();
  const tabList = h("div", { class: "tab-list" });
  for (const t of TABS) {
    const btn = h(
      "button",
      {
        class: "tab-btn",
        title: t.label,
        onclick: () => {
          State.activeTab = t.id;
          if (t.id === "files" && !State.currentDir) {
            void navigateDir(null);
          }
          State.emit();
        },
      },
      svg(t.icon, 14),
      h("span", { text: t.label }),
    ) as HTMLButtonElement;
    tabBtns.set(t.id, btn);
    tabList.append(btn);
  }

  const settingsBtn = h(
    "button",
    {
      class: "icon-btn",
      title: "Settings",
      onclick: () => {
        State.activeTab = "settings";
        State.emit();
      },
    },
    svg(ICONS.settings, 14),
  ) as HTMLButtonElement;

  const pinBtn = h(
    "button",
    {
      class: "icon-btn",
      title: "Pin open",
      onclick: () => {
        State.pinned = !State.pinned;
        State.emit();
      },
    },
    svg(ICONS.pin, 13),
  ) as HTMLButtonElement;

  const collapseBtn = h(
    "button",
    {
      class: "icon-btn",
      title: "Hide (Esc)",
      onclick: () => collapseToHandle(),
    },
    svg(ICONS.chevronUp, 15, "0 0 24 24", false),
  );

  const tabBar = h(
    "div",
    { class: "tab-bar" },
    tabList,
    h("div", { class: "tab-actions" }, settingsBtn, pinBtn, collapseBtn),
  );

  const viewSlot = h("div", { class: "view-slot" });
  expandedWrap.append(tabBar, viewSlot, toastEl);
  pill.append(handleEl, compact.el, peek.el, expandedWrap);
  root.append(pill);

  let currentViewId: TabId | null = null;
  function render() {
    const mode = State.mode;
    const playing = State.media.available && State.media.status === "Playing";
    pill.classList.toggle("handle-mode", mode === "handle");
    pill.classList.toggle("compact-mode", mode === "compact");
    pill.classList.toggle("peek-mode", mode === "peek");
    pill.classList.toggle("expanded-mode", mode === "expanded");
    pill.classList.toggle("media-active", playing);
    pill.classList.toggle("drag-over", State.dragOver);

    if (mode === "compact") compact.sync();
    if (mode === "peek") peek.sync();

    for (const [id, btn] of tabBtns) {
      btn.classList.toggle("active", id === State.activeTab);
    }
    settingsBtn.classList.toggle("active", State.activeTab === "settings");
    pinBtn.classList.toggle("active", State.pinned);
    pinBtn.title = State.pinned ? "Unpin (auto-hide)" : "Pin open";

    if (currentViewId !== State.activeTab) {
      clear(viewSlot);
      viewSlot.append(views[State.activeTab].el);
      currentViewId = State.activeTab;
    }
    if (mode === "expanded") {
      views[State.activeTab].sync();
    }

    if (State.toast) {
      toastEl.textContent = State.toast;
      toastEl.classList.add("show");
    } else {
      toastEl.classList.remove("show");
    }

    scheduleRectSync();
  }

  State.subscribe(render);

  // Focus management for typing in Notes / Settings / Files filter
  const isEditable = (t: EventTarget | null) =>
    t instanceof HTMLInputElement ||
    t instanceof HTMLTextAreaElement ||
    t instanceof HTMLSelectElement;

  document.addEventListener("focusin", (e) => {
    if (isEditable(e.target) && (e.target as HTMLElement).getAttribute("type") !== "range") {
      State.inputFocused = true;
      cancelLeaveTimer();
      void Bridge.focusWindow(true);
    }
  });

  document.addEventListener("focusout", (e) => {
    if (isEditable(e.target)) {
      window.setTimeout(() => {
        if (!isEditable(document.activeElement)) {
          State.inputFocused = false;
          void Bridge.focusWindow(false);
        }
      }, 40);
    }
  });

  // Escape hides back to thin handle
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && State.mode !== "handle") {
      collapseToHandle();
    }
  });

  // Hover handle → peek (if media active) or compact pill; mouseleave → retract
  pill.addEventListener("mouseenter", () => {
    cancelLeaveTimer();
    cancelHoverTimer();
    if (State.mode === "handle" && !State.dragOver) {
      hoverTimer = window.setTimeout(() => {
        hoverTimer = null;
        if (State.mode !== "handle") return;
        State.mode = State.media.available ? "peek" : "compact";
        void refreshMedia();
        void refreshSystem();
        State.emit();
        scheduleRectSync();
      }, 80);
    }
  });

  pill.addEventListener("mouseleave", () => {
    cancelHoverTimer();
    if (State.dragOver || State.inputFocused) return;
    if (State.mode === "compact" || State.mode === "peek") {
      leaveTimer = window.setTimeout(() => {
        leaveTimer = null;
        if (State.mode === "compact" || State.mode === "peek") {
          State.mode = "handle";
          State.emit();
          scheduleRectSync();
        }
      }, 320);
      return;
    }
    if (State.mode === "expanded" && !State.pinned) {
      const ms = Math.max(300, (State.settings.autoCloseSeconds || 1.8) * 1000);
      leaveTimer = window.setTimeout(() => {
        if (!State.pinned && !State.inputFocused && !State.dragOver && State.mode === "expanded") {
          collapseToHandle();
        }
      }, ms);
    }
  });

  // Observe pill resize for crisp click-through rect updates
  const ro = new ResizeObserver(() => pushRect());
  ro.observe(pill);

  // Tauri boot
  const boot = await Bridge.boot();
  if (boot) {
    State.settings = boot.settings;
    State.version = boot.version;
    State.quickDirs = boot.quickDirs;
    State.notes = boot.notes;
    State.clipboard = boot.clipboard ?? [];
    State.ensureSelectedNote();
    void navigateDir(null);
  }

  void onEvent<ClipItem[]>("clipboard-changed", (items) => {
    State.clipboard = items;
    State.emit();
  });

  // Tray / single-instance toggle events
  void onEvent<string>("tray", (cmd) => {
    if (cmd === "settings") {
      expand("settings");
    } else if (cmd === "toggle") {
      toggle();
    }
  });

  void onEvent<Settings>("settings-changed", (s) => {
    State.settings = s;
    State.emit();
  });

  // Drag-and-drop opens the dropped folder (or parent folder of a file) in Files tab
  void onDragDrop(async (ev) => {
    if (ev.type === "enter" || ev.type === "over") {
      if (!State.dragOver) {
        State.dragOver = true;
        expand("files");
      }
    } else if (ev.type === "leave") {
      State.dragOver = false;
      State.emit();
    } else if (ev.type === "drop") {
      State.dragOver = false;
      const first = ev.paths?.[0];
      if (first) {
        await navigateDir(first);
        State.showToast(`Opened ${State.currentDir?.displayPath ?? "folder"}`);
      }
      State.emit();
    }
  });

  // Initial render + polling
  render();
  void refreshMedia();
  void refreshSystem();

  window.setInterval(() => {
    void refreshMedia();
    void refreshSystem();
  }, 2000);

  // Smooth live elapsed time & progress bar tick
  window.setInterval(() => {
    if (State.mode === "peek" && State.media.available) {
      peek.tick();
    } else if (State.mode === "expanded" && State.activeTab === "home" && State.media.available) {
      homeView.tick?.();
    }
  }, 500);

  // Extra clock tick every 15s when compact pill is shown
  window.setInterval(() => {
    if (State.mode === "compact") compact.sync();
  }, 15000);
}
