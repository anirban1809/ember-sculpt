// Writes every choice from the Preferences window to a file, and reads it back.
// mac/Sources/EmberModel/PreferencesFile.swift uses the same names, so a file
// from one app also works in the other.

import { SHADING_CHOICES } from "./panels.js";
import {
  changePreference, FASTEST, MOVE_STEPS, PREFERENCE_NAMES, readPreference, SCALE_STEPS, SLOWEST, START_CHOICES,
  TURN_STEPS,
} from "./preferences.js";
import { readChangedKeys, useChangedKeys } from "./shortcuts.js";
import { chooseTheme, readChosenTheme, THEME_CHOICES } from "./theme.js";

// Tells this file apart from other files that end in .json.
const KIND = "ember-model-preferences";

const SPEED_NAMES = ["zoomSpeed", "orbitSpeed"];

// The preferences where only certain values can be chosen. The others are speeds
// or switches.
const CHOICES = {
  startDocument: START_CHOICES,
  modelShading: SHADING_CHOICES,
  sculptShading: SHADING_CHOICES,
  topologyShading: SHADING_CHOICES,
  uvShading: SHADING_CHOICES,
  moveStep: MOVE_STEPS,
  turnStep: TURN_STEPS,
  scaleStep: SCALE_STEPS,
};

export function writePreferencesFile(grid, showsSideViews) {
  const contents = {
    kind: KIND,
    theme: readChosenTheme(),
    showsSideViews: showsSideViews,
    grid: grid,
    shortcuts: readChangedKeys(),
  };
  for (const name of PREFERENCE_NAMES) {
    contents[name] = readPreference(name);
  }
  return JSON.stringify(contents, null, 2);
}

// Returns the contents, or null if this isn't a preferences file.
export function readPreferencesFile(text) {
  let contents = null;
  try {
    contents = JSON.parse(text);
  } catch {
    return null;
  }
  if (contents === null || contents.kind !== KIND) {
    return null;
  }
  return contents;
}

// Uses the choices from a file. Anything the file doesn't have stays as it is.
// `actions` has run(command), settings and toggleSideViews().
// Returns how many choices can't be used here.
export function usePreferencesFile(contents, actions) {
  let leftOutCount = 0;

  for (const name of PREFERENCE_NAMES) {
    const value = contents[name];
    if (value === undefined) {
      continue;
    }
    if (isAllowed(name, value)) {
      changePreference(name, value);
    } else {
      leftOutCount += 1;
    }
  }

  if (contents.theme !== undefined) {
    if (isOneOf(THEME_CHOICES, contents.theme)) {
      chooseTheme(contents.theme);
    } else {
      leftOutCount += 1;
    }
  }

  if (contents.showsSideViews !== undefined) {
    if (typeof contents.showsSideViews !== "boolean") {
      leftOutCount += 1;
    } else if (contents.showsSideViews !== actions.settings.showsSideViews) {
      actions.toggleSideViews();
    }
  }

  if (isGroupOfValues(contents.grid)) {
    const couldUseGrid = useGrid(contents.grid, actions.run);
    if (!couldUseGrid) {
      leftOutCount += 1;
    }
  }
  if (isGroupOfValues(contents.shortcuts)) {
    leftOutCount += useChangedKeys(contents.shortcuts);
  }
  return leftOutCount;
}

// True for a value in curly brackets.
function isGroupOfValues(value) {
  return typeof value === "object" && value !== null;
}

function isOneOf(choices, value) {
  return choices.some(([allowedValue]) => allowedValue === value);
}

function isAllowed(name, value) {
  if (CHOICES[name] !== undefined) {
    return isOneOf(CHOICES[name], value);
  }
  if (SPEED_NAMES.includes(name)) {
    return typeof value === "number" && value >= SLOWEST && value <= FASTEST;
  }
  return typeof value === "boolean";
}

// The engine checks each value. Returns false if it refused one.
function useGrid(grid, run) {
  // The unit comes first, because the spacing is measured in it.
  const commands = [
    `grid unit ${grid.unit}`,
    `grid spacing ${grid.spacing}`,
    `grid size ${grid.linesEachSide}`,
    `grid infinite ${grid.isInfinite ? 1 : 0}`,
  ];
  for (const command of commands) {
    const succeeded = run(command);
    if (!succeeded) {
      return false;
    }
  }
  return true;
}
