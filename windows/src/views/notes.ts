// Multi-note scratchpad: slim left list + debounced auto-save editor on right.

import { h, svg, clear } from "../core/dom";
import { ICONS } from "../core/icons";
import { Bridge, type NoteItem } from "../core/bridge";
import { State } from "../core/state";
import type { ViewHost } from "./home";

export function buildNotes(): ViewHost {
  const el = h("div", { class: "panel-body notes-view" });
  const sidebar = h("div", { class: "notes-side" });
  const noteList = h("div", { class: "notes-list scroll" });
  const editorPane = h("div", { class: "notes-editor" });

  const newBtn = h(
    "button",
    {
      class: "text-btn add",
      onclick: () => {
        const now = Date.now();
        const note: NoteItem = {
          id: `n-${now}`,
          title: `Note ${State.notes.length + 1}`,
          content: "",
          updatedAt: now,
        };
        State.notes.unshift(note);
        State.selectedNoteId = note.id;
        persist();
        sync(true);
        titleInput.focus();
      },
    },
    svg(ICONS.plus, 12),
    h("span", { text: "New" }),
  );

  sidebar.append(newBtn, noteList);

  const titleInput = h("input", {
    type: "text",
    class: "note-title-input",
    placeholder: "Note title",
    spellcheck: "false",
  }) as HTMLInputElement;

  const contentArea = h("textarea", {
    class: "note-textarea scroll",
    placeholder: "Write something quick…",
    spellcheck: "true",
  }) as HTMLTextAreaElement;

  let saveTimer: number | null = null;
  function persist() {
    if (saveTimer != null) window.clearTimeout(saveTimer);
    saveTimer = window.setTimeout(() => {
      saveTimer = null;
      void Bridge.notesSave(State.notes);
    }, 350);
  }

  function currentNote(): NoteItem | undefined {
    return State.notes.find((n) => n.id === State.selectedNoteId);
  }

  titleInput.addEventListener("input", () => {
    const n = currentNote();
    if (!n) return;
    n.title = titleInput.value;
    n.updatedAt = Date.now();
    renderList();
    persist();
  });

  contentArea.addEventListener("input", () => {
    const n = currentNote();
    if (!n) return;
    n.content = contentArea.value;
    n.updatedAt = Date.now();
    persist();
  });

  const copyBtn = h(
    "button",
    {
      class: "mini-btn",
      title: "Copy note text",
      onclick: async () => {
        const n = currentNote();
        if (!n) return;
        await Bridge.copyText(n.content);
        State.showToast("Note copied");
      },
    },
    svg(ICONS.copy, 13),
  );

  const delBtn = h(
    "button",
    {
      class: "mini-btn danger",
      title: "Delete note",
      onclick: () => {
        if (!State.selectedNoteId) return;
        State.notes = State.notes.filter((n) => n.id !== State.selectedNoteId);
        State.ensureSelectedNote();
        persist();
        sync(true);
      },
    },
    svg(ICONS.trash, 13),
  );

  const editorHead = h("div", { class: "note-head" }, titleInput, copyBtn, delBtn);
  const emptyEditor = h("div", { class: "empty-state", text: "Click + New to create a note." });
  editorPane.append(editorHead, contentArea);

  el.append(sidebar, editorPane);

  let lastListKey = "";
  let lastSelectedId: string | null = null;

  function renderList() {
    const key = State.notes.map((n) => `${n.id}:${n.title}`).join("|") + "::" + (State.selectedNoteId ?? "");
    if (key === lastListKey) return;
    lastListKey = key;
    clear(noteList);

    for (const note of State.notes) {
      const active = note.id === State.selectedNoteId;
      noteList.append(
        h("button", {
          class: active ? "note-item active" : "note-item",
          text: note.title.trim() || "Untitled",
          onclick: () => {
            State.selectedNoteId = note.id;
            sync(true);
          },
        }),
      );
    }
  }

  function sync(force = false) {
    State.ensureSelectedNote();
    renderList();

    const active = currentNote();
    if (!active) {
      clear(editorPane);
      editorPane.append(emptyEditor);
      lastSelectedId = null;
      return;
    }

    if (!editorHead.isConnected) {
      clear(editorPane);
      editorPane.append(editorHead, contentArea);
    }

    if (force || active.id !== lastSelectedId) {
      titleInput.value = active.title;
      contentArea.value = active.content;
      lastSelectedId = active.id;
    }
  }

  sync(true);
  return { el, sync };
}
