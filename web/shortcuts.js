// Keyboard shortcuts that can be changed. The list of actions and their normal
// keys comes from shortcuts.json. Only changes are stored in the browser.
//
// A shortcut is written like "Mod+Shift+Z". Mod is Command on a Mac and Ctrl
// everywhere else.

import { button, element, group } from "./controls.js";

const STORAGE_KEY = "ember-model-shortcuts";
const IS_MAC = navigator.platform.startsWith("Mac");

// In the order that Mac menus show them.
const MAC_MODIFIERS = [["Ctrl", "\u2303"], ["Alt", "\u2325"], ["Shift", "\u21e7"], ["Mod", "\u2318"]];

// Browsers use other names for some keys.
const KEY_NAMES = {
  " ": "Space",
  "+": "Plus",
  Backspace: "Delete",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
};
const NOT_SHORTCUTS = ["Shift", "Control", "Alt", "Meta", "CapsLock", "Dead", "Process", "Unidentified", "Escape"];
// Keys that buttons and sliders need, so they only work as shortcuts in the view.
export const KEYS_USED_BY_CONTROLS = ["Tab", "Shift+Tab", "Space", "Enter", "Up", "Down", "Left", "Right"];

let actions = [];
let reservedKeys = [];
// Action names and the keys chosen for them. Empty text means no shortcut.
let changedKeys = {};
let onChange = () => {};

export async function loadShortcuts(tellAboutChange) {
  const response = await fetch("shortcuts.json");
  const list = await response.json();
  actions = list.actions;
  reservedKeys = list.reservedInBrowsers;
  onChange = tellAboutChange;
  try {
    const stored = JSON.parse(localStorage.getItem(STORAGE_KEY));
    if (stored !== null) {
      changedKeys = stored;
    }
  } catch {
    // The stored text is damaged. Start again with the normal keys.
    changedKeys = {};
  }
}

function normalKeys(action) {
  return action.webKeys === undefined ? action.keys : action.webKeys;
}

function currentKeys(action) {
  const changed = changedKeys[action.id];
  return changed === undefined ? normalKeys(action) : changed;
}

function setKeys(action, keys) {
  if (keys === normalKeys(action)) {
    delete changedKeys[action.id];
  } else {
    changedKeys[action.id] = keys;
  }
  localStorage.setItem(STORAGE_KEY, JSON.stringify(changedKeys));
  onChange();
}

// Turns a key press into text such as "Mod+S". Returns null for a key that
// can't be a shortcut, such as Shift alone.
export function readKeys(event) {
  if (NOT_SHORTCUTS.includes(event.key)) {
    return null;
  }
  let key = KEY_NAMES[event.key] || event.key;
  if (event.code.startsWith("Digit")) {
    // With Shift held, the browser reports "!" for 1. Use the key itself.
    key = event.code.slice("Digit".length);
  } else if (event.altKey && event.code.startsWith("Key")) {
    // With Option held, a Mac reports special letters.
    key = event.code.slice("Key".length);
  } else if (key.length === 1) {
    key = key.toUpperCase();
  }

  const parts = [];
  const hasMod = IS_MAC ? event.metaKey : event.ctrlKey;
  if (hasMod) {
    parts.push("Mod");
  }
  if (IS_MAC && event.ctrlKey) {
    parts.push("Ctrl");
  }
  if (event.altKey) {
    parts.push("Alt");
  }
  if (event.shiftKey) {
    parts.push("Shift");
  }
  parts.push(key);
  return parts.join("+");
}

export function findAction(keys, workspace) {
  return actions.find((action) => {
    const worksHere = action.workspace === undefined || action.workspace === workspace;
    return worksHere && currentKeys(action) === keys;
  });
}

// The way people expect to see a shortcut on this computer.
function writeKeys(keys) {
  if (keys === "") {
    return "";
  }
  const parts = keys.split("+").map((part) => (part === "Plus" ? "+" : part));
  if (!IS_MAC) {
    return parts.map((part) => (part === "Mod" ? "Ctrl" : part)).join("+");
  }
  const key = parts[parts.length - 1];
  let symbols = "";
  for (const [modifier, symbol] of MAC_MODIFIERS) {
    if (parts.includes(modifier)) {
      symbols += symbol;
    }
  }
  return symbols + key;
}

// The shortcut of an action as text, or empty text if it has none.
export function shortcutText(actionId) {
  const action = actions.find((candidate) => candidate.id === actionId);
  return action === undefined ? "" : writeKeys(currentKeys(action));
}

// For example "Move (W)".
export function withShortcut(label, actionId) {
  const text = shortcutText(actionId);
  return text === "" ? label : `${label} (${text})`;
}

// ----- The window for changing shortcuts -----

let recordedAction = null;
// Set when the chosen keys already belong to another action.
let clash = null;

export function showShortcutsDialog() {
  recordedAction = null;
  clash = null;
  drawRows();
  document.getElementById("shortcuts-dialog").showModal();
}

export function connectShortcutsDialog() {
  const dialog = document.getElementById("shortcuts-dialog");
  document.getElementById("reset-shortcuts").addEventListener("click", () => {
    changedKeys = {};
    localStorage.removeItem(STORAGE_KEY);
    recordedAction = null;
    clash = null;
    onChange();
    drawRows();
  });
  dialog.addEventListener("keydown", (event) => {
    if (recordedAction === null) {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") {
      recordedAction = null;
      drawRows();
      return;
    }
    const keys = readKeys(event);
    if (keys !== null) {
      chooseKeys(recordedAction, keys);
    }
  });
}

function chooseKeys(action, keys) {
  recordedAction = null;
  if (reservedKeys.includes(keys)) {
    clash = { action: action, text: `The browser keeps ${writeKeys(keys)} for itself. Choose another.` };
    drawRows();
    return;
  }
  const other = actions.find((candidate) => {
    const canMeet =
      candidate.workspace === undefined ||
      action.workspace === undefined ||
      candidate.workspace === action.workspace;
    return candidate.id !== action.id && canMeet && currentKeys(candidate) === keys;
  });
  if (other !== undefined) {
    clash = { action: action, other: other, keys: keys, text: `${writeKeys(keys)} is used by ${other.title}.` };
    drawRows();
    return;
  }
  clash = null;
  setKeys(action, keys);
  drawRows();
}

function drawRows() {
  const list = document.getElementById("shortcuts-list");
  const scrollPlace = list.scrollTop;
  list.replaceChildren();
  let section = "";
  for (const action of actions) {
    if (action.section !== section) {
      section = action.section;
      list.append(element("h3", "", section));
    }
    list.append(makeRow(action));
    if (clash !== null && clash.action === action) {
      list.append(makeClashRow());
    }
  }
  list.scrollTop = scrollPlace;
  const recordingButton = list.querySelector(".is-recording");
  if (recordingButton !== null) {
    // Keys must reach this window and not the page behind it.
    recordingButton.focus();
  }
}

function makeRow(action) {
  const keys = currentKeys(action);
  const isRecording = recordedAction === action;
  const keyButton = button(isRecording ? "Press keys..." : writeKeys(keys) || "None", () => {
    recordedAction = isRecording ? null : action;
    clash = null;
    drawRows();
  }, { className: isRecording ? "key-button is-recording" : "key-button" });
  keyButton.setAttribute("aria-label", `Change shortcut for ${action.title}, now ${writeKeys(keys) || "none"}`);

  const clear = button("Clear", () => {
    clash = null;
    setKeys(action, "");
    drawRows();
  }, { className: "small-button" });
  clear.disabled = keys === "";
  const reset = button("Reset", () => {
    clash = null;
    chooseKeys(action, normalKeys(action));
  }, { className: "small-button" });
  reset.disabled = keys === normalKeys(action);
  return group("shortcut-row", element("span", "", action.title), keyButton, clear, reset);
}

function makeClashRow() {
  const row = group("clash-row", element("span", "", clash.text));
  if (clash.other !== undefined) {
    const { action, other, keys } = clash;
    row.append(button("Use it here instead", () => {
      clash = null;
      setKeys(other, "");
      setKeys(action, keys);
      drawRows();
    }));
  }
  row.append(button("Cancel", () => {
    clash = null;
    drawRows();
  }));
  return row;
}
