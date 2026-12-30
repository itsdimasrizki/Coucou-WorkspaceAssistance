// Built-in Directory Browser ("Files" tab): navigate folders, quick-jump,
// filter entries, toggle hidden dotfiles, open/reveal/copy files inline.

import { h, svg, clear } from "../core/dom";
import { ICONS } from "../core/icons";
import { Bridge } from "../core/bridge";
import { State } from "../core/state";
import type { ViewHost } from "./home";

function formatBytes(bytes: number): string {
  if (bytes <= 0) return "";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function buildFiles(onNavigate: (path: string | null) => Promise<void>): ViewHost {
  const el = h("div", { class: "panel-body files-view" });

  const upBtn = h(
    "button",
    {
      class: "mini-btn",
      title: "Parent folder",
      onclick: () => {
        if (State.currentDir?.parent) {
          State.dirFilter = "";
          filterInput.value = "";
          void onNavigate(State.currentDir.parent);
        }
      },
    },
    svg(ICONS.chevronLeft, 14, "0 0 24 24", false),
  ) as HTMLButtonElement;

  const pathBtn = h("button", {
    class: "files-path",
    title: "Click to copy path",
    onclick: async () => {
      if (!State.currentDir) return;
      await Bridge.copyText(State.currentDir.path);
      State.showToast("Path copied");
    },
  }) as HTMLButtonElement;

  const filterInput = h("input", {
    type: "text",
    class: "files-filter",
    placeholder: "Filter…",
    spellcheck: "false",
    autocomplete: "off",
  }) as HTMLInputElement;

  filterInput.addEventListener("input", () => {
    State.dirFilter = filterInput.value;
    syncList();
  });

  const hiddenBtn = h(
    "button",
    {
      class: "mini-btn",
      title: "Toggle hidden files",
      onclick: () => {
        State.showHidden = !State.showHidden;
        void onNavigate(State.currentDir?.path ?? null);
      },
    },
    svg(ICONS.eye, 13),
  ) as HTMLButtonElement;

  const openExtBtn = h(
    "button",
    {
      class: "mini-btn",
      title: "Open folder in Files",
      onclick: () => {
        if (State.currentDir) void Bridge.revealPath(State.currentDir.path);
      },
    },
    svg(ICONS.external, 13),
  ) as HTMLButtonElement;

  const navBar = h("div", { class: "files-nav" }, upBtn, pathBtn, filterInput, hiddenBtn, openExtBtn);
  const quickBar = h("div", { class: "files-quick" });
  const list = h("div", { class: "files-list scroll" });

  el.append(navBar, quickBar, list);

  let lastQuickKey = "";
  let lastListKey = "";

  function syncQuick() {
    const curPath = State.currentDir?.path ?? "";
    const key = State.quickDirs.map((q) => q.path).join("|") + "::" + curPath;
    if (key === lastQuickKey) return;
    lastQuickKey = key;
    clear(quickBar);

    for (const q of State.quickDirs) {
      const active = curPath === q.path;
      quickBar.append(
        h("button", {
          class: active ? "files-quick-btn active" : "files-quick-btn",
          text: q.name,
          onclick: () => {
            State.dirFilter = "";
            filterInput.value = "";
            void onNavigate(q.path);
          },
        }),
      );
    }
  }

  function syncList() {
    const dir = State.currentDir;
    const filter = State.dirFilter.trim().toLowerCase();
    const key = `${dir?.path ?? ""}|${State.showHidden}|${filter}|${dir?.entries.length ?? 0}`;
    if (key === lastListKey) return;
    lastListKey = key;

    clear(list);
    if (!dir) {
      list.append(h("div", { class: "empty-state", text: "Loading directory…" }));
      return;
    }

    const entries = filter
      ? dir.entries.filter((e) => e.name.toLowerCase().includes(filter))
      : dir.entries;

    if (entries.length === 0) {
      list.append(
        h("div", {
          class: "empty-state",
          text: filter ? "No matching files." : "Folder is empty.",
        }),
      );
      return;
    }

    for (const entry of entries) {
      const meta = entry.isDir ? "Folder" : formatBytes(entry.size);
      const row = h(
        "div",
        {
          class: entry.isDir ? "files-row dir" : "files-row",
          onclick: () => {
            if (entry.isDir) {
              State.dirFilter = "";
              filterInput.value = "";
              void onNavigate(entry.path);
            } else {
              void Bridge.openPath(entry.path);
            }
          },
        },
        h("span", { class: entry.isDir ? "files-icon dir" : "files-icon" }, svg(entry.isDir ? ICONS.folder : ICONS.file, 14)),
        h(
          "div",
          { class: "files-info", title: entry.path },
          h("div", { class: "files-name", text: entry.name }),
          meta ? h("div", { class: "files-meta", text: meta }) : null,
        ),
        h(
          "div",
          { class: "files-actions" },
          h(
            "button",
            {
              class: "mini-btn",
              title: "Copy file (Ctrl+V in Files / apps)",
              onclick: async (e: Event) => {
                e.stopPropagation();
                await Bridge.copyFiles([entry.path]);
                State.showToast(`Copied ${entry.name}`);
              },
            },
            svg(ICONS.copy, 12),
          ),
          h(
            "button",
            {
              class: "mini-btn",
              title: entry.isDir ? "Open folder" : "Open file",
              onclick: (e: Event) => {
                e.stopPropagation();
                void Bridge.openPath(entry.path);
              },
            },
            svg(ICONS.external, 12),
          ),
          h(
            "button",
            {
              class: "mini-btn",
              title: "Reveal in Files",
              onclick: (e: Event) => {
                e.stopPropagation();
                void Bridge.revealPath(entry.path);
              },
            },
            svg(ICONS.folder, 12),
          ),
        ),
      );
      list.append(row);
    }
  }

  function sync() {
    const dir = State.currentDir;
    upBtn.disabled = !dir?.parent;
    pathBtn.textContent = dir?.displayPath ?? "~";
    hiddenBtn.classList.toggle("active", State.showHidden);
    syncQuick();
    syncList();
  }

  sync();
  return { el, sync };
}
