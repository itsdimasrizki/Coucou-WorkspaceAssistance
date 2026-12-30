// Clipboard History tab: live list of copied text entries with filter,
// one-click re-copy, delete, and clear all.

import { h, svg, clear } from "../core/dom";
import { ICONS } from "../core/icons";
import { Bridge } from "../core/bridge";
import { State } from "../core/state";
import type { ViewHost } from "./home";

function formatAgo(ts: number): string {
  const sec = Math.max(0, Math.floor((Date.now() - ts) / 1000));
  if (sec < 60) return "just now";
  if (sec < 3600) return `${Math.floor(sec / 60)}m ago`;
  if (sec < 86400) return `${Math.floor(sec / 3600)}h ago`;
  return `${Math.floor(sec / 86400)}d ago`;
}

export function buildClipboard(): ViewHost {
  const el = h("div", { class: "panel-body clip-view" });
  let filterText = "";

  const filterInput = h("input", {
    type: "text",
    class: "clip-filter",
    placeholder: "Filter clipboard history…",
    spellcheck: "false",
    autocomplete: "off",
  }) as HTMLInputElement;

  filterInput.addEventListener("input", () => {
    filterText = filterInput.value;
    sync(true);
  });

  const clearBtn = h("button", {
    class: "text-btn danger",
    text: "Clear",
    onclick: async () => {
      const updated = await Bridge.clipboardClear();
      if (updated) {
        State.clipboard = updated;
        State.showToast("Clipboard cleared");
      }
    },
  });

  const head = h("div", { class: "clip-head" }, filterInput, clearBtn);
  const list = h("div", { class: "clip-list scroll" });
  el.append(head, list);

  let lastKey = "";

  function sync(force = false) {
    const q = filterText.trim().toLowerCase();
    const key = `${q}::${State.clipboard.map((i) => `${i.id}:${i.timestamp}`).join("|")}`;
    if (!force && key === lastKey) return;
    lastKey = key;

    clearBtn.style.display = State.clipboard.length > 0 ? "" : "none";
    clear(list);

    const items = q
      ? State.clipboard.filter((i) => i.text.toLowerCase().includes(q))
      : State.clipboard;

    if (items.length === 0) {
      list.append(
        h("div", {
          class: "empty-state",
          text: q
            ? "No matching clipboard entries."
            : "Copy any text with Ctrl+C and it will appear here.",
        }),
      );
      return;
    }

    for (const item of items) {
      const preview = item.text.replace(/\s+/g, " ").trim();
      const row = h(
        "div",
        {
          class: "clip-row",
          title: "Click to copy again",
          onclick: async () => {
            await Bridge.copyText(item.text);
            State.showToast("Copied!");
          },
        },
        h(
          "div",
          { class: "clip-content" },
          h("div", { class: "clip-text", text: preview }),
          h("div", { class: "clip-meta", text: `${formatAgo(item.timestamp)} · ${item.text.length} chars` }),
        ),
        h(
          "button",
          {
            class: "mini-btn danger",
            title: "Remove entry",
            onclick: async (e: Event) => {
              e.stopPropagation();
              const updated = await Bridge.clipboardRemove(item.id);
              if (updated) {
                State.clipboard = updated;
                State.emit();
              }
            },
          },
          svg(ICONS.trash, 12),
        ),
      );
      list.append(row);
    }
  }

  sync(true);
  return { el, sync };
}
