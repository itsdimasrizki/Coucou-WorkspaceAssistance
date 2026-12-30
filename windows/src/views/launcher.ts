// Quick Launcher tab: 2-column grid of rounded dark tiles.

import { h, svg, clear } from "../core/dom";
import { ICONS } from "../core/icons";
import { Bridge, type LauncherItem } from "../core/bridge";
import { State } from "../core/state";
import type { ViewHost } from "./home";

function iconFor(item: LauncherItem): string {
  if (item.kind === "folder") return ICONS.folder;
  if (item.kind === "url") return ICONS.globe;
  if (item.target === "terminal") return ICONS.terminal;
  return ICONS.launcher;
}

export function buildLauncher(onLaunched: () => void): ViewHost {
  const el = h("div", { class: "panel-body launcher-view scroll" });
  const grid = h("div", { class: "launcher-grid" });
  el.append(grid);

  let lastKey = "";

  function sync() {
    const key = State.settings.launchers.map((l) => `${l.id}|${l.name}|${l.kind}|${l.target}`).join(";");
    if (key === lastKey) return;
    lastKey = key;
    clear(grid);

    if (State.settings.launchers.length === 0) {
      grid.append(
        h("div", { class: "empty-state", text: "No shortcuts yet. Add them in the Settings tab." }),
      );
      return;
    }

    for (const item of State.settings.launchers) {
      const tile = h(
        "button",
        {
          class: "launcher-tile",
          title: item.target,
          onclick: async () => {
            await Bridge.launchItem(item.kind, item.target);
            State.showToast(`Opened ${item.name}`);
            if (!State.pinned) onLaunched();
          },
        },
        h("span", { class: "launcher-icon" }, svg(iconFor(item), 18)),
        h(
          "span",
          { class: "launcher-meta" },
          h("b", { text: item.name }),
          h("small", { text: item.kind === "url" ? item.target.replace(/^https?:\/\//, "") : item.target }),
        ),
      );
      grid.append(tile);
    }
  }

  sync();
  return { el, sync };
}
