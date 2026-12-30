// Hover Media Peek card: artwork/video thumbnail, live seekable progress bar,
// elapsed/total time, and Prev / Play-Pause / Stop / Next controls.

import { h, svg, clear } from "../core/dom";
import { ICONS } from "../core/icons";
import { Bridge } from "../core/bridge";
import { State } from "../core/state";

export interface PeekHost {
  el: HTMLElement;
  sync: () => void;
  tick: () => void;
}

export function formatTimeUs(us: number): string {
  const totalSec = Math.max(0, Math.floor(us / 1_000_000));
  const hrs = Math.floor(totalSec / 3600);
  const mins = Math.floor((totalSec % 3600) / 60);
  const secs = totalSec % 60;
  if (hrs > 0) {
    return `${hrs}:${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
  }
  return `${mins}:${String(secs).padStart(2, "0")}`;
}

export function livePositionUs(): number {
  const m = State.media;
  let pos = m.positionUs || 0;
  if (m.status === "Playing") {
    pos += Math.max(0, Date.now() - State.mediaSyncedAt) * 1000;
  }
  if (m.lengthUs > 0 && pos > m.lengthUs) {
    pos = m.lengthUs;
  }
  return Math.max(0, pos);
}

export function buildPeek(onExpand: () => void, onRefreshMedia: () => void): PeekHost {
  const el = h("div", { class: "peek-wrap" });

  const artSlot = h("div", { class: "peek-art-slot", onclick: onExpand });
  const playerEl = h("div", { class: "media-player" });
  const titleEl = h("div", { class: "media-title" });
  const artistEl = h("div", { class: "media-artist" });
  const infoEl = h("div", { class: "peek-info", onclick: onExpand }, playerEl, titleEl, artistEl);

  const expandBtn = h(
    "button",
    {
      class: "icon-btn tiny",
      title: "Open full bar",
      onclick: (e: Event) => {
        e.stopPropagation();
        onExpand();
      },
    },
    svg(ICONS.chevronDown, 15, "0 0 24 24", false),
  );

  const topRow = h("div", { class: "peek-top" }, artSlot, infoEl, expandBtn);

  const elapsedEl = h("span", { class: "media-time", text: "0:00" });
  const durationEl = h("span", { class: "media-time", text: "0:00" });
  const seekInput = h("input", {
    type: "range",
    class: "media-seek",
    min: "0",
    max: "1000",
    step: "1",
    value: "0",
  }) as HTMLInputElement;

  let isSeeking = false;
  seekInput.addEventListener("pointerdown", () => {
    isSeeking = true;
  });
  seekInput.addEventListener("input", () => {
    const len = State.media.lengthUs;
    if (len <= 0) return;
    const ratio = Number(seekInput.value) / 1000;
    const targetUs = Math.round(len * ratio);
    elapsedEl.textContent = formatTimeUs(targetUs);
    seekInput.style.setProperty("--pct", `${(ratio * 100).toFixed(2)}%`);
  });
  seekInput.addEventListener("change", async () => {
    const len = State.media.lengthUs;
    if (len > 0) {
      const ratio = Number(seekInput.value) / 1000;
      const targetUs = Math.round(len * ratio);
      State.media.positionUs = targetUs;
      State.mediaSyncedAt = Date.now();
      await Bridge.mediaSeek(targetUs);
      window.setTimeout(onRefreshMedia, 140);
    }
    isSeeking = false;
  });
  seekInput.addEventListener("pointerup", () => {
    window.setTimeout(() => {
      isSeeking = false;
    }, 80);
  });

  const progressRow = h("div", { class: "peek-progress" }, elapsedEl, seekInput, durationEl);

  const ctrl = (action: "previous" | "play_pause" | "stop" | "next", icon: string, label: string, primary = false) =>
    h(
      "button",
      {
        class: primary ? "media-ctrl primary" : "media-ctrl",
        title: label,
        onclick: async (e: Event) => {
          e.stopPropagation();
          await Bridge.mediaControl(action);
          if (action === "stop") {
            State.media.positionUs = 0;
            State.media.status = "Stopped";
            State.mediaSyncedAt = Date.now();
          }
          window.setTimeout(onRefreshMedia, 140);
        },
      },
      svg(icon, primary ? 15 : 13),
    ) as HTMLButtonElement;

  const playPauseBtn = ctrl("play_pause", ICONS.play, "Play / Pause", true);
  const controlsRow = h(
    "div",
    { class: "peek-controls" },
    ctrl("previous", ICONS.prev, "Previous"),
    playPauseBtn,
    ctrl("stop", ICONS.stop, "Stop"),
    ctrl("next", ICONS.next, "Next"),
  );

  el.append(topRow, progressRow, controlsRow);

  let lastArtKey = "";
  let lastPlaying: boolean | null = null;

  function tick() {
    if (isSeeking) return;
    const m = State.media;
    const pos = livePositionUs();
    const len = m.lengthUs || 0;
    elapsedEl.textContent = formatTimeUs(pos);
    durationEl.textContent = len > 0 ? formatTimeUs(len) : "--:--";
    seekInput.disabled = len <= 0 || !m.canSeek;
    if (len > 0) {
      const ratio = Math.min(1, Math.max(0, pos / len));
      seekInput.value = String(Math.round(ratio * 1000));
      seekInput.style.setProperty("--pct", `${(ratio * 100).toFixed(2)}%`);
    } else {
      seekInput.value = "0";
      seekInput.style.setProperty("--pct", "0%");
    }
  }

  function sync() {
    const m = State.media;
    playerEl.textContent = m.player || "Media";
    titleEl.textContent = m.title || "Nothing Playing";
    artistEl.textContent = m.artist || (m.status === "Playing" ? "Playing" : "Paused");

    const artKey = m.artUrl ?? "";
    if (artKey !== lastArtKey) {
      lastArtKey = artKey;
      clear(artSlot);
      if (m.artUrl) {
        artSlot.append(h("img", { class: "peek-art", src: m.artUrl, alt: "" }));
      } else {
        artSlot.append(h("div", { class: "peek-art placeholder" }, svg(ICONS.music, 22)));
      }
    }

    const isPlaying = m.available && m.status === "Playing";
    if (isPlaying !== lastPlaying) {
      lastPlaying = isPlaying;
      clear(playPauseBtn);
      playPauseBtn.append(svg(isPlaying ? ICONS.pause : ICONS.play, 15));
      playPauseBtn.title = isPlaying ? "Pause" : "Play";
    }

    tick();
  }

  sync();
  return { el, sync, tick };
}
