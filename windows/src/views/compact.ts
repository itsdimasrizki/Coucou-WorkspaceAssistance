// Compact Dynamic Island pill: shows active media + quick play/pause,
// otherwise live clock + CPU/RAM mini readout.

import { h, svg, clear } from "../core/dom";
import { ICONS } from "../core/icons";
import { Bridge } from "../core/bridge";
import { State } from "../core/state";

export interface CompactHost {
  el: HTMLElement;
  sync: () => void;
}

function clockText(): string {
  const now = new Date();
  const hh = String(now.getHours()).padStart(2, "0");
  const mm = String(now.getMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}

export function buildCompact(onExpand: () => void, onRefreshMedia: () => void): CompactHost {
  const el = h("div", { class: "compact" });

  el.addEventListener("click", (e) => {
    const target = e.target as HTMLElement | null;
    if (target?.closest(".compact-btn")) return;
    onExpand();
  });

  let lastKey = "";

  function sync() {
    const { media, system, dragOver } = State;
    const isPlaying = media.available && media.status === "Playing";
    const showMedia = media.available && media.title.trim().length > 0;
    const time = clockText();
    const key = [
      dragOver ? "drag" : "",
      showMedia ? `${media.status}|${media.title}|${media.artUrl ?? ""}` : "idle",
      time,
      system.cpuPercent,
      system.memPercent,
    ].join("::");

    if (key === lastKey) return;
    lastKey = key;
    clear(el);

    if (dragOver) {
      el.append(
        h("span", { class: "compact-drag" }, svg(ICONS.folder, 13), h("span", { text: "Drop to open folder" })),
      );
      return;
    }

    if (showMedia) {
      const art = media.artUrl
        ? h("img", { class: "compact-art", src: media.artUrl, alt: "" })
        : h("span", { class: isPlaying ? "eq playing" : "eq" }, h("i"), h("i"), h("i"));

      const ppBtn = h(
        "button",
        {
          class: "compact-btn",
          title: isPlaying ? "Pause" : "Play",
          onclick: async (e: Event) => {
            e.stopPropagation();
            await Bridge.mediaControl("play_pause");
            window.setTimeout(onRefreshMedia, 140);
          },
        },
        svg(isPlaying ? ICONS.pause : ICONS.play, 12),
      );

      el.append(art, h("span", { class: "compact-title", text: media.title }), ppBtn);
      return;
    }

    el.append(
      h("span", { class: "compact-clock", text: time }),
      h("span", { class: "compact-sep" }),
      h("span", { class: "compact-metric", text: `CPU ${system.cpuPercent}%` }),
      h("span", { class: "compact-metric", text: `RAM ${system.memPercent}%` }),
    );
  }

  sync();
  return { el, sync };
}
