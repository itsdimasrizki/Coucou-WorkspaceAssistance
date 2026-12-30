// Inline Settings tab: Display & Behavior + Quick Launcher manager.

import { h, svg, clear } from "../core/dom";
import { ICONS } from "../core/icons";
import { Bridge, type LauncherItem } from "../core/bridge";
import { State } from "../core/state";
import type { ViewHost } from "./home";

export function buildSettings(): ViewHost {
  const el = h("div", { class: "panel-body settings-view scroll" });

  // Display & Behavior controls
  const offsetInput = h("input", {
    type: "number",
    class: "set-input num",
    min: "0",
    max: "200",
    step: "1",
  }) as HTMLInputElement;

  const autoCloseInput = h("input", {
    type: "number",
    class: "set-input num",
    min: "0.5",
    max: "30",
    step: "0.5",
  }) as HTMLInputElement;

  const screenSelect = h(
    "select",
    { class: "set-input" },
    h("option", { value: "primary", text: "Primary display" }),
    h("option", { value: "cursor", text: "Under cursor" }),
  ) as HTMLSelectElement;

  const autostartBtn = h("button", { class: "switch" });

  function saveSettings() {
    void Bridge.saveSettings(State.settings);
    State.emit();
  }

  offsetInput.addEventListener("change", () => {
    const val = Math.max(0, Math.min(200, Number(offsetInput.value) || 0));
    State.settings.topOffset = val;
    offsetInput.value = String(val);
    saveSettings();
  });

  autoCloseInput.addEventListener("change", () => {
    const val = Math.max(0.5, Math.min(30, Number(autoCloseInput.value) || 1.8));
    State.settings.autoCloseSeconds = val;
    autoCloseInput.value = String(val);
    saveSettings();
  });

  screenSelect.addEventListener("change", () => {
    State.settings.screen = screenSelect.value === "cursor" ? "cursor" : "primary";
    saveSettings();
  });

  autostartBtn.addEventListener("click", () => {
    State.settings.autostart = !State.settings.autostart;
    saveSettings();
  });

  const displaySection = h(
    "div",
    { class: "set-section" },
    h("div", { class: "set-title", text: "Display & Behavior" }),
    h("div", { class: "set-row" }, h("label", { text: "Top offset (px)" }), offsetInput),
    h("div", { class: "set-row" }, h("label", { text: "Auto-collapse (s)" }), autoCloseInput),
    h("div", { class: "set-row" }, h("label", { text: "Monitor" }), screenSelect),
    h("div", { class: "set-row" }, h("label", { text: "Launch at startup" }), autostartBtn),
  );

  // Launcher Manager
  const launcherList = h("div", { class: "set-launchers" });
  const nameInput = h("input", {
    type: "text",
    class: "set-input",
    placeholder: "Name",
    spellcheck: "false",
  }) as HTMLInputElement;
  const kindSelect = h(
    "select",
    { class: "set-input" },
    h("option", { value: "app", text: "App" }),
    h("option", { value: "folder", text: "Folder" }),
    h("option", { value: "url", text: "URL" }),
  ) as HTMLSelectElement;
  const targetInput = h("input", {
    type: "text",
    class: "set-input",
    placeholder: "Target (code / ~/dir / https://…)",
    spellcheck: "false",
  }) as HTMLInputElement;

  const addBtn = h(
    "button",
    {
      class: "text-btn add",
      onclick: () => {
        const name = nameInput.value.trim();
        const target = targetInput.value.trim();
        if (!name || !target) return;
        const item: LauncherItem = {
          id: `l-${Date.now()}`,
          name,
          kind: kindSelect.value as LauncherItem["kind"],
          target,
        };
        State.settings.launchers = [...State.settings.launchers, item];
        nameInput.value = "";
        targetInput.value = "";
        saveSettings();
        State.showToast(`Added ${name}`);
      },
    },
    svg(ICONS.plus, 12),
    h("span", { text: "Add" }),
  );

  const launcherSection = h(
    "div",
    { class: "set-section" },
    h("div", { class: "set-title", text: "Quick Launcher Shortcuts" }),
    launcherList,
    h("div", { class: "set-add-row" }, nameInput, kindSelect, targetInput, addBtn),
  );

  const footer = h(
    "div",
    { class: "set-footer" },
    h("span", { class: "set-ver", text: `Coucou ${State.version}` }),
    h("button", {
      class: "text-btn danger",
      text: "Quit Coucou",
      onclick: () => void Bridge.quit(),
    }),
  );

  el.append(displaySection, launcherSection, footer);

  let lastKey = "";
  function sync() {
    const s = State.settings;
    if (document.activeElement !== offsetInput) offsetInput.value = String(s.topOffset);
    if (document.activeElement !== autoCloseInput) autoCloseInput.value = String(s.autoCloseSeconds);
    screenSelect.value = s.screen;
    autostartBtn.classList.toggle("on", s.autostart);

    const key = s.launchers.map((l) => `${l.id}|${l.name}|${l.kind}|${l.target}`).join(";");
    if (key === lastKey) return;
    lastKey = key;
    clear(launcherList);

    for (const item of s.launchers) {
      launcherList.append(
        h(
          "div",
          { class: "set-launcher-row" },
          h("span", { class: "set-badge", text: item.kind }),
          h("b", { text: item.name }),
          h("span", { class: "set-target", text: item.target }),
          h(
            "button",
            {
              class: "mini-btn danger",
              title: "Delete shortcut",
              onclick: () => {
                State.settings.launchers = State.settings.launchers.filter((l) => l.id !== item.id);
                saveSettings();
              },
            },
            svg(ICONS.trash, 12),
          ),
        ),
      );
    }
  }

  sync();
  return { el, sync };
}
