// The Preferences window: the pages on the left, and the chosen page on the
// right. Every change counts at once.
// mac/Sources/EmberModel/PreferencesWindow.swift has the same pages.

import { buildApart, check, element, formatPercent, group, radioButtons, slider } from "./controls.js";
import { GRID_UNITS, gridDials, SHADING_CHOICES } from "./panels.js";
import {
  changePreference, FASTEST, MOVE_STEPS, readPreference, resetPreferences, SCALE_STEPS, SLOWEST, START_CHOICES,
  TURN_STEPS,
} from "./preferences.js";
import { readPreferencesFile, usePreferencesFile, writePreferencesFile } from "./preferences-file.js";
import { buildShortcutsPage, resetShortcuts } from "./shortcuts.js";
import { download, pickFile } from "./storage.js";
import { chooseTheme, readChosenTheme, THEME_CHOICES } from "./theme.js";

const SPEED_STEP = 0.05;

const FILE_NAME = "Ember Model preferences.json";

// Each page has build(), which returns its contents, and reset().
const PAGES = [
  { name: "general", label: "General", build: buildGeneralPage, reset: resetGeneralPage },
  { name: "navigation", label: "Navigation", build: buildNavigationPage, reset: resetNavigationPage },
  { name: "view", label: "3D view", build: buildViewPage, reset: resetViewPage },
  { name: "editing", label: "Editing", build: buildEditingPage, reset: resetEditingPage },
  { name: "keyboard", label: "Keyboard", build: buildKeyboardPage, reset: resetShortcuts },
];

// From app.js: run(command), readState(), settings and toggleSideViews().
let actions = null;
let chosenPage = PAGES[0];
// Updates the controls of the page that is open.
let refreshPage = () => {};

export function connectPreferencesDialog(appActions) {
  actions = appActions;
  document.getElementById("reset-preferences").addEventListener("click", () => {
    chosenPage.reset();
    showPage();
  });
  document.getElementById("import-preferences").addEventListener("click", () => {
    pickFile(".json", importPreferences);
  });
  document.getElementById("export-preferences").addEventListener("click", () => {
    const state = actions.readState();
    download(FILE_NAME, writePreferencesFile(state.grid, actions.settings.showsSideViews));
  });
}

function importPreferences(fileName, text) {
  const contents = readPreferencesFile(text);
  if (contents === null) {
    showNotice(`${fileName} isn't a preferences file from Ember Model.`, true);
    return;
  }
  const leftOutCount = usePreferencesFile(contents, actions);
  showPage();
  let notice = `Imported ${fileName}.`;
  if (leftOutCount === 1) {
    notice += " 1 choice can't be used here and was left out.";
  } else if (leftOutCount > 1) {
    notice += ` ${leftOutCount} choices can't be used here and were left out.`;
  }
  showNotice(notice, leftOutCount > 0);
}

// Says how importing went. Empty text hides it.
function showNotice(text, isProblem) {
  const notice = document.getElementById("preferences-notice");
  notice.textContent = text;
  notice.hidden = text === "";
  notice.classList.toggle("is-problem", isProblem);
}

// Opens the window. Without a page name, it shows the page it showed last.
export function showPreferences(pageName) {
  const wantedPage = PAGES.find((page) => page.name === pageName);
  if (wantedPage !== undefined) {
    chosenPage = wantedPage;
  }
  showPage();
  document.getElementById("preferences-dialog").showModal();
}

// Called after every change in the app, because the grid, the theme and the
// side views can also be changed elsewhere.
export function refreshPreferences(state) {
  refreshPage(state);
}

function showPage() {
  showNotice("", false);
  const list = document.getElementById("preferences-pages");
  list.replaceChildren();
  for (const page of PAGES) {
    const row = element("button", "dialog-list-row", page.label);
    row.type = "button";
    row.setAttribute("aria-pressed", String(page === chosenPage));
    row.addEventListener("click", () => {
      chosenPage = page;
      showPage();
      list.querySelector("[aria-pressed=true]").focus();
    });
    list.append(row);
  }

  const holder = document.getElementById("preferences-page");
  refreshPage = buildApart(() => {
    holder.replaceChildren(element("h3", "", chosenPage.label), ...chosenPage.build());
  });
  holder.scrollTop = 0;
  refreshPage(actions.readState());
}

// ----- General -----

function buildGeneralPage() {
  return [
    preferenceRow("Theme", radioButtons("theme", "Theme", THEME_CHOICES, readChosenTheme, chooseTheme)),
    preferenceRow("Start with", choice("startDocument", "Start with", START_CHOICES)),
    preferenceRow("Side views", check(
      "Show the front, right and top views",
      () => actions.settings.showsSideViews,
      actions.toggleSideViews,
    )),
    note("To change the text size, use the browser's own zoom."),
  ];
}

function resetGeneralPage() {
  resetPreferences(["startDocument"]);
  chooseTheme("dark");
  if (!actions.settings.showsSideViews) {
    actions.toggleSideViews();
  }
}

// ----- Navigation -----

function buildNavigationPage() {
  return [
    preferenceRow("Zoom", preferenceSwitch("zoomsToPointer", "Zoom toward the pointer")),
    note("When this is off, zooming goes toward the middle of the view."),
    preferenceRow("", preferenceSwitch("reversesScroll", "Reverse the scroll direction")),
    preferenceRow("Zoom speed", speedSlider("zoomSpeed", "Zoom speed")),
    preferenceRow("Orbit speed", speedSlider("orbitSpeed", "Orbit speed")),
    preferenceRow("Views", preferenceSwitch("turnsSmoothly", "Turn smoothly to a new view")),
  ];
}

function resetNavigationPage() {
  resetPreferences(["zoomsToPointer", "reversesScroll", "zoomSpeed", "orbitSpeed", "turnsSmoothly"]);
}

// ----- 3D view -----

function buildViewPage() {
  const { run } = actions;
  const units = GRID_UNITS.map((unit) => [unit, unit]);
  return [
    element("p", "note", "How surfaces look when you switch to a workspace. The bar below the view changes it for the moment."),
    preferenceRow("Model", choice("modelShading", "Shading in Model", SHADING_CHOICES)),
    preferenceRow("Sculpt", choice("sculptShading", "Shading in Sculpt", SHADING_CHOICES)),
    preferenceRow("Topology", choice("topologyShading", "Shading in Topology", SHADING_CHOICES)),
    preferenceRow("UV Layout", choice("uvShading", "Shading in UV Layout", SHADING_CHOICES)),
    preferenceRow("Wires", preferenceSwitch("showsWiresInTopology", "Show wires in Topology")),
    element("h3", "", "Grid"),
    preferenceRow("Unit", radioButtons(
      "gridUnit",
      "Grid unit",
      units,
      (state) => state.grid.unit,
      (unit) => run(`grid unit ${unit}`),
    )),
    preferenceRow("Size", check(
      "Infinite grid",
      (state) => state.grid.isInfinite,
      (isOn) => run(`grid infinite ${isOn ? 1 : 0}`),
    )),
    preferenceRow("Lines", group("dials", ...gridDials(run))),
  ];
}

function resetViewPage() {
  resetPreferences(["modelShading", "sculptShading", "topologyShading", "uvShading", "showsWiresInTopology"]);
  actions.run("grid reset");
}

// ----- Editing -----

function buildEditingPage() {
  return [
    element("p", "note", "Hold Ctrl while dragging a handle to change things in even steps."),
    preferenceRow("Move by", choice("moveStep", "Move by", MOVE_STEPS)),
    preferenceRow("Rotate by", choice("turnStep", "Rotate by", TURN_STEPS)),
    preferenceRow("Scale by", choice("scaleStep", "Scale by", SCALE_STEPS)),
  ];
}

function resetEditingPage() {
  resetPreferences(["moveStep", "turnStep", "scaleStep"]);
}

// ----- Keyboard -----

function buildKeyboardPage() {
  return [
    element("p", "note", "Click a shortcut, then press the new keys. Press Escape to keep the old ones."),
    buildShortcutsPage(),
  ];
}

// ----- Rows -----

// A name on the left, and a control that lines up with those of other rows.
function preferenceRow(label, control) {
  return group("preference-row", element("span", "", label), control);
}

// An explanation that lines up with the controls.
function note(text) {
  return group("preference-row", element("span"), element("p", "note", text));
}

function preferenceSwitch(name, label) {
  return check(label, () => readPreference(name), (isOn) => changePreference(name, isOn));
}

function choice(name, label, choices) {
  return radioButtons(name, label, choices, () => readPreference(name), (value) => changePreference(name, value));
}

function speedSlider(name, label) {
  return slider({
    label: label,
    lowest: SLOWEST,
    highest: FASTEST,
    step: SPEED_STEP,
    format: formatPercent,
    read: () => readPreference(name),
    change: (value) => changePreference(name, value),
  });
}
