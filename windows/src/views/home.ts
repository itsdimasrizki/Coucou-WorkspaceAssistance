// Home tab: Brave Quick Search bar + MPRIS Media Card + System Monitor (CPU, RAM, Battery, Net Speed, Volume).

import { h, svg, clear } from "../core/dom";
import { ICONS } from "../core/icons";
import { Bridge } from "../core/bridge";
import { State } from "../core/state";
import { formatTimeUs, livePositionUs } from "./peek";

export interface ViewHost {
  el: HTMLElement;
  sync: () => void;
  tick?: () => void;
}

function formatRate(bps: number): string {
  if (bps < 1024) return `${bps} B/s`;
  if (bps < 1024 * 1024) return `${(bps / 1024).toFixed(0)} KB/s`;
  return `${(bps / (1024 * 1024)).toFixed(1)} MB/s`;
}

export function buildHome(
  onRefreshMedia: () => void,
  onRefreshSystem: () => void,
  onSearched: () => void,
): ViewHost {
  const el = h("div", { class: "panel-body home-view" });

  // Brave Quick Search bar
  const searchInput = h("input", {
    type: "text",
    class: "search-input",
    placeholder: "Search web or enter URL (opens in Brave)…",
    spellcheck: "false",
    autocomplete: "off",
  }) as HTMLInputElement;

  async function submitSearch() {
    const q = searchInput.value.trim();
    if (!q) return;
    await Bridge.searchInBrave(q);
    searchInput.value = "";
    State.showToast("Opened in Brave");
    if (!State.pinned) onSearched();
  }

  searchInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      void submitSearch();
    }
  });

  const searchSendBtn = h(
    "button",
    {
      class: "search-send",
      title: "Open new tab in Brave (Enter)",
      onclick: () => void submitSearch(),
    },
    svg(ICONS.send, 13),
  );

  const searchBar = h(
    "div",
    { class: "search-bar" },
    h("span", { class: "search-icon" }, svg(ICONS.search, 13)),
    searchInput,
    searchSendBtn,
  );

  const mediaCard = h("div", { class: "card media-card" });
  const sysCard = h("div", { class: "card sys-card" });
  el.append(searchBar, mediaCard, sysCard);

  let lastMediaKey = "";
  let lastSysKey = "";
  let isDraggingVolume = false;
  let isSeeking = false;

  const elapsedEl = h("span", { class: "media-time", text: "0:00" });
  const durationEl = h("span", { class: "media-time", text: "--:--" });
  const seekInput = h("input", {
    type: "range",
    class: "media-seek",
    min: "0",
    max: "1000",
    step: "1",
    value: "0",
  }) as HTMLInputElement;

  seekInput.addEventListener("pointerdown", () => {
    isSeeking = true;
  });
  seekInput.addEventListener("input", () => {
    const len = State.media.lengthUs;
    if (len <= 0) return;
    const ratio = Number(seekInput.value) / 1000;
    elapsedEl.textContent = formatTimeUs(Math.round(len * ratio));
    seekInput.style.setProperty("--pct", `${(ratio * 100).toFixed(2)}%`);
  });
  seekInput.addEventListener("change", async () => {
    const len = State.media.lengthUs;
    if (len > 0) {
      const targetUs = Math.round(len * (Number(seekInput.value) / 1000));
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

  const mediaProgress = h("div", { class: "peek-progress compact-prog" }, elapsedEl, seekInput, durationEl);

  const volInput = h("input", {
    type: "range",
    class: "vol-slider",
    min: "0",
    max: "100",
    step: "1",
    value: "50",
  }) as HTMLInputElement;

  volInput.addEventListener("pointerdown", () => {
    isDraggingVolume = true;
  });
  volInput.addEventListener("pointerup", () => {
    isDraggingVolume = false;
  });
  volInput.addEventListener("input", () => {
    const val = Number(volInput.value);
    State.system.volumePercent = val;
    State.system.volumeMuted = val === 0;
    volPctLabel.textContent = `${val}%`;
    void Bridge.setVolume(val);
  });
  volInput.addEventListener("change", () => {
    isDraggingVolume = false;
    window.setTimeout(onRefreshSystem, 120);
  });

  const volPctLabel = h("span", { class: "vol-pct", text: "--" });
  const muteBtn = h("button", {
    class: "icon-btn tiny",
    title: "Mute / Unmute",
    onclick: async () => {
      await Bridge.toggleMute();
      window.setTimeout(onRefreshSystem, 120);
    },
  });

  const volRow = h("div", { class: "vol-row" }, muteBtn, volInput, volPctLabel);

  const metricsGrid = h("div", { class: "metrics-grid" });
  sysCard.append(metricsGrid, volRow);

  function tick() {
    if (isSeeking || !State.media.available) return;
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

  function syncMedia() {
    const { media } = State;
    const isPlaying = media.available && media.status === "Playing";
    const key = `${media.available}|${media.player}|${media.status}|${media.title}|${media.artist}|${media.artUrl ?? ""}`;
    if (key !== lastMediaKey) {
      lastMediaKey = key;
      clear(mediaCard);

      if (!media.available) {
        mediaCard.append(
          h(
            "div",
            { class: "media-top-row" },
            h("div", { class: "media-art-placeholder" }, svg(ICONS.music, 20)),
            h(
              "div",
              { class: "media-info" },
              h("div", { class: "media-title muted", text: "Nothing Playing" }),
              h("div", { class: "media-artist", text: "Start Brave, Spotify, or any MPRIS player" }),
            ),
          ),
        );
        return;
      }

      const art = media.artUrl
        ? h("img", { class: "media-art", src: media.artUrl, alt: "" })
        : h("div", { class: "media-art-placeholder" }, svg(ICONS.music, 20));

      const ctrl = (action: "previous" | "play_pause" | "stop" | "next", icon: string, label: string, primary = false) =>
        h(
          "button",
          {
            class: primary ? "media-ctrl primary" : "media-ctrl sm",
            title: label,
            onclick: async () => {
              await Bridge.mediaControl(action);
              if (action === "stop") {
                State.media.positionUs = 0;
                State.media.status = "Stopped";
                State.mediaSyncedAt = Date.now();
              }
              window.setTimeout(onRefreshMedia, 140);
            },
          },
          svg(icon, primary ? 14 : 12),
        );

      mediaCard.append(
        h(
          "div",
          { class: "media-top-row" },
          art,
          h(
            "div",
            { class: "media-info" },
            h("div", { class: "media-player", text: media.player || "Media" }),
            h("div", { class: "media-title", text: media.title }),
            h("div", { class: "media-artist", text: media.artist || "Unknown artist" }),
          ),
          h(
            "div",
            { class: "media-controls" },
            ctrl("previous", ICONS.prev, "Previous"),
            ctrl("play_pause", isPlaying ? ICONS.pause : ICONS.play, isPlaying ? "Pause" : "Play", true),
            ctrl("stop", ICONS.stop, "Stop"),
            ctrl("next", ICONS.next, "Next"),
          ),
        ),
        mediaProgress,
      );
    }

    tick();
  }

  function metricBox(label: string, value: string, sub: string, pct?: number) {
    return h(
      "div",
      { class: "metric-box" },
      h("div", { class: "metric-top" }, h("span", { class: "metric-label", text: label }), h("span", { class: "metric-val", text: value })),
      pct != null
        ? h("div", { class: "metric-bar" }, h("i", { style: `width:${Math.max(2, Math.min(100, pct))}%` }))
        : null,
      h("div", { class: "metric-sub", text: sub }),
    );
  }

  function netBox(rxBps: number, txBps: number) {
    return h(
      "div",
      { class: "metric-box net" },
      h("div", { class: "metric-top" }, h("span", { class: "metric-label", text: "NET" })),
      h("div", { class: "net-line", text: `↓ ${formatRate(rxBps)}` }),
      h("div", { class: "net-line up", text: `↑ ${formatRate(txBps)}` }),
    );
  }

  function syncSystem() {
    const s = State.system;
    const key = `${s.cpuPercent}|${s.memUsedGb}|${s.memTotalGb}|${s.memPercent}|${s.batteryPercent}|${s.batteryCharging}|${s.volumePercent}|${s.volumeMuted}|${s.netRxBps}|${s.netTxBps}`;
    if (key === lastSysKey && !isDraggingVolume) return;
    lastSysKey = key;

    clear(metricsGrid);
    metricsGrid.append(
      metricBox("CPU", `${s.cpuPercent}%`, "Processor", s.cpuPercent),
      metricBox("RAM", `${s.memPercent}%`, `${s.memUsedGb}/${s.memTotalGb}G`, s.memPercent),
      metricBox(
        "BAT",
        s.batteryPercent != null ? `${s.batteryPercent}%` : "AC",
        s.batteryPercent != null ? (s.batteryCharging ? "Charging" : "Battery") : "Plugged",
        s.batteryPercent ?? 100,
      ),
      netBox(s.netRxBps, s.netTxBps),
    );

    clear(muteBtn);
    muteBtn.append(svg(s.volumeMuted || s.volumePercent === 0 ? ICONS.volumeOff : ICONS.volumeOn, 15));

    if (!isDraggingVolume && s.volumePercent != null) {
      volInput.value = String(s.volumePercent);
      volPctLabel.textContent = s.volumeMuted ? "Muted" : `${s.volumePercent}%`;
    } else if (s.volumePercent == null) {
      volPctLabel.textContent = "N/A";
    }
  }

  function sync() {
    syncMedia();
    syncSystem();
  }

  sync();
  return { el, sync, tick };
}
