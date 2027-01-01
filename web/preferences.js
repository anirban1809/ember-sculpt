// Choices from the Preferences window that are remembered in this browser.
// mac/Sources/EmberModel/Preferences.swift has the same list.
//
// The theme, the side views, the grid and the shortcuts are also in that window,
// but are remembered elsewhere.

const STORAGE_KEY = "ember-model-preferences";

// What the app can show when it starts, as [value, label] pairs.
export const START_CHOICES = [["last", "Last saved"], ["sample", "Drake head"], ["empty", "Empty"]];

// 1 is the normal zoom and orbit speed.
export const SLOWEST = 0.25;
export const FASTEST = 3;

// The steps of a handle while Ctrl is held, as [value, label] pairs. They are in
// meters, in degrees, and as a share of the size.
export const MOVE_STEPS = [[0.01, "1 cm"], [0.05, "5 cm"], [0.1, "10 cm"], [0.5, "50 cm"], [1, "1 m"]];
export const TURN_STEPS = [[5, "5\u00b0"], [10, "10\u00b0"], [15, "15\u00b0"], [30, "30\u00b0"], [45, "45\u00b0"]];
export const SCALE_STEPS = [[0.05, "5%"], [0.1, "10%"], [0.25, "25%"], [0.5, "50%"]];

const NORMAL_VALUES = {
  startDocument: "last",
  // False zooms toward the middle of the view.
  zoomsToPointer: true,
  zoomSpeed: 1,
  reversesScroll: false,
  orbitSpeed: 1,
  turnsSmoothly: true,
  // How surfaces look after switching to a workspace.
  modelShading: "lit",
  sculptShading: "clay",
  topologyShading: "clay",
  uvShading: "clay",
  // Wires help when rebuilding faces, but hide the shape elsewhere.
  showsWiresInTopology: true,
  moveStep: 0.1,
  turnStep: 15,
  scaleStep: 0.1,
};

export const PREFERENCE_NAMES = Object.keys(NORMAL_VALUES);

// Only the values that someone changed.
let changedValues = readSavedValues();
let onChange = () => {};

function readSavedValues() {
  const known = {};
  try {
    const saved = JSON.parse(localStorage.getItem(STORAGE_KEY));
    if (saved === null) {
      return known;
    }
    for (const [name, normalValue] of Object.entries(NORMAL_VALUES)) {
      if (typeof saved[name] === typeof normalValue) {
        known[name] = saved[name];
      }
    }
  } catch {
    // The stored text is damaged. Start again with the normal values.
  }
  return known;
}

export function readPreference(name) {
  const changed = changedValues[name];
  return changed === undefined ? NORMAL_VALUES[name] : changed;
}

export function changePreference(name, value) {
  changedValues[name] = value;
  localStorage.setItem(STORAGE_KEY, JSON.stringify(changedValues));
  onChange(name);
}

export function resetPreferences(names) {
  for (const name of names) {
    changePreference(name, NORMAL_VALUES[name]);
  }
}

// `change` is given the name of each preference that changes.
export function onPreferenceChange(change) {
  onChange = change;
}
