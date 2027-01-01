// Starts the web app and connects its pieces: the engine, the drawing, the
// panels, the menus, the pointer and the keyboard.

import { loadEngine } from "./engine.js";
import { Renderer, SHADING } from "./renderer.js";
import { button, element, formatCount, refreshControls, refreshDraggedControls } from "./controls.js";
import { askForName, askToChoose, connectCloseButtons } from "./dialogs.js";
import { connectExportDialog, showExportDialog } from "./export-dialog.js";
import { buildPanels } from "./panels.js";
import { buildMenuBar, connectMenus } from "./menus.js";
import { NavigationBall } from "./navigation-ball.js";
import { groupPickedParts, resetPartsList } from "./parts-list.js";
import { onPreferenceChange, readPreference } from "./preferences.js";
import { connectPreferencesDialog, refreshPreferences, showPreferences } from "./preferences-dialog.js";
import { findAction, KEYS_USED_BY_CONTROLS, loadShortcuts, readKeys, shortcutText } from "./shortcuts.js";
import { download, listSavedNames, loadFromBrowser, pickFile, pickFiles, readFiles, readLastDocumentName, saveInBrowser } from "./storage.js";
import { chooseTheme, onThemeChange, readChosenTheme, readShownTheme, THEME_CHOICES } from "./theme.js";

const WORKSPACES = [["model", "Model"], ["sculpt", "Sculpt"], ["topology", "Topology"], ["uv", "UV Layout"]];
const MESSAGE_SECONDS = 5;
const SIDE_VIEWS_KEY = "ember-model-shows-side-views";
const GRID_KEY = "ember-model-grid";
// The ending downloaded documents get.
const DOCUMENT_ENDING = ".siri";
// Endings the file picker offers for documents. Older documents were saved as .ember.
const DOCUMENT_ENDINGS = `${DOCUMENT_ENDING},.ember`;


const canvas = document.getElementById("canvas");
let engine = null;
let renderer = null;
let state = null;
let regions = [];
let navigationBall = null;
let needsDrawing = true;
let savedEditCount = 0;
let messageTimer = null;
// Where a drag began, so it keeps going to the same view.
let dragRegion = null;

// Choices that only affect this screen, so the engine doesn't know them.
const settings = {
  shading: "lit",
  showsWires: false,
  showsChecker: true,
  showsUvChecker: false,
  showsSeams: true,
  // How far across the main view the line between the two cages is, from 0 to 1.
  splitShare: 0.5,
  // Remembered in the browser. They show unless someone has hidden them.
  showsSideViews: localStorage.getItem(SIDE_VIEWS_KEY) !== "no",
  extrudeDistance: 0.1,
  insetAmount: 0.02,
  copyCount: 18,
  combineDetail: 160,
  // The ids of the parts to combine with and to repeat around. Null means none
  // is chosen, or the middle of the scene.
  otherPartId: null,
  repeatCenterId: null,
  targetFaces: 8000,
  cageSmoothing: 8,
  angleLimit: 66,
  islandGap: 0.008,
};

// ----- Commands and state -----

function run(command) {
  const oldWorkspace = state.workspace;
  const succeeded = engine.run(command);
  refresh();
  if (state.workspace !== oldWorkspace) {
    showWorkspace();
  }
  if (command.startsWith("grid ")) {
    localStorage.setItem(GRID_KEY, JSON.stringify(state.grid));
  }
  showMessage(state.message, !succeeded);
  return succeeded;
}

function refresh() {
  state = engine.readState();
  refreshControls(state);
  refreshPreferences(state);
  document.getElementById("document-name").textContent = state.documentName;
  document.getElementById("save-status").textContent = hasUnsavedChanges() ? "Not saved" : "Saved in this browser";
  document.getElementById("status-help").textContent = readStatusHelp();
  document.getElementById("status-facts").textContent = readStatusFacts();
  for (const tab of document.querySelectorAll("#workspace-tabs button")) {
    tab.setAttribute("aria-pressed", String(tab.dataset.workspace === state.workspace));
  }
  placeRegions();
  needsDrawing = true;
}

// How well the faces of the active part are shaped.
function readStatusFacts() {
  const details = state.activeDetails;
  if (details === undefined) {
    return "";
  }
  const faceCount = state.parts[state.activePart].faces;
  const fourSidedPercent = Math.floor((details.fourSided / faceCount) * 100);
  const fourSided = details.fourSided === faceCount ? "all four-sided" : `${fourSidedPercent}% four-sided`;
  return `Quality ${details.averageQuality.toFixed(2)}, ${fourSided}`;
}

// What the mouse and the most useful keys do in this workspace.
function readStatusHelp() {
  let parts = [];
  if (state.workspace === "model") {
    parts = ["Click: select", "Drag: orbit", "Shift + right drag: pan", "Wheel: zoom"];
  } else if (state.workspace === "sculpt") {
    parts = ["Drag: sculpt", "Ctrl: carve", "Shift: smooth", "Drag empty space: orbit", "Wheel: zoom"];
    const smaller = shortcutText("brush-smaller");
    const bigger = shortcutText("brush-bigger");
    if (smaller !== "" && bigger !== "") {
      parts.push(`${smaller} and ${bigger}: brush size`);
    }
  } else if (state.workspace === "topology") {
    parts = ["Drag: orbit", "Shift + right drag: pan", "Wheel: zoom"];
  } else {
    parts = ["Drag an island: move it", "Drag empty space: pan", "Wheel: zoom"];
  }
  return parts.join(" \u00b7 ");
}

function showWorkspace() {
  useDisplayPreferences();
  buildPanels(state.workspace, {
    run, settings, changeSetting, openExportDialog, toggleSideViews, toggleTheme, readState: () => state,
  });
  renderer.forgetSideViews();
  refresh();
  if (state.workspace === "uv") {
    // Only now does the engine know the size of the layout view.
    engine.run("uv frame");
  }
}

// ----- Preferences -----

function useDisplayPreferences() {
  settings.showsWires = state.workspace === "topology" && readPreference("showsWiresInTopology");
  settings.shading = readPreference(`${state.workspace}Shading`);
}

function sendPreferencesToEngine() {
  engine.run(`prefer orbit-speed ${readPreference("orbitSpeed")}`);
  engine.run(`prefer smooth-turns ${readPreference("turnsSmoothly") ? 1 : 0}`);
  engine.run(`prefer move-step ${readPreference("moveStep")}`);
  engine.run(`prefer turn-step ${readPreference("turnStep")}`);
  engine.run(`prefer scale-step ${readPreference("scaleStep")}`);
}

// `name` is the preference that was changed. Only that one is used, so that
// another one doesn't undo what was chosen in the bar below the view.
function usePreference(name) {
  if (name === `${state.workspace}Shading`) {
    settings.shading = readPreference(name);
  } else if (name === "showsWiresInTopology" && state.workspace === "topology") {
    settings.showsWires = readPreference(name);
  }
  sendPreferencesToEngine();
  refresh();
}

function useSavedGrid() {
  let grid = null;
  try {
    grid = JSON.parse(localStorage.getItem(GRID_KEY));
  } catch {
    // The stored text is damaged. Start again with the normal grid.
  }
  if (grid === null) {
    return;
  }
  // The unit comes first, because the spacing is measured in it.
  engine.run(`grid unit ${grid.unit}`);
  engine.run(`grid spacing ${grid.spacing}`);
  engine.run(`grid size ${grid.linesEachSide}`);
  engine.run(`grid infinite ${grid.isInfinite ? 1 : 0}`);
}

function changeSetting(name, value) {
  settings[name] = value;
  refreshControls(state);
  needsDrawing = true;
}

function showMessage(text, isProblem) {
  const box = document.getElementById("message");
  clearTimeout(messageTimer);
  box.hidden = text === "";
  box.textContent = text;
  box.classList.toggle("is-problem", isProblem);
  messageTimer = setTimeout(() => {
    box.hidden = true;
  }, MESSAGE_SECONDS * 1000);
}

function toggleSideViews() {
  settings.showsSideViews = !settings.showsSideViews;
  localStorage.setItem(SIDE_VIEWS_KEY, settings.showsSideViews ? "yes" : "no");
  refresh();
}

// Called after another theme was chosen, and once at the start.
function useTheme() {
  engine.run(`theme ${readShownTheme()}`);
  refresh();
}

function toggleTheme() {
  chooseTheme(readShownTheme() === "dark" ? "light" : "dark");
}

// ----- Files -----

function hasUnsavedChanges() {
  return state.editCount !== savedEditCount;
}

// Asks what to do with unsaved changes. Returns false if the person cancels.
async function mayLoseChanges() {
  if (!hasUnsavedChanges()) {
    return true;
  }
  const answer = await askToChoose({
    title: "Save changes?",
    text: `\u201c${state.documentName}\u201d has changes that will be lost if you don't save them.`,
    buttons: [
      { label: "Don't save", value: "lose", isAtStart: true },
      { label: "Cancel", value: null },
      { label: "Save", value: "save", isMain: true },
    ],
  });
  if (answer === "save") {
    return save();
  }
  return answer === "lose";
}

// Opening a document starts its edit count again from zero.
function openText(text, fallbackName) {
  if (!engine.open(text, false)) {
    refresh();
    showMessage(state.message, true);
    return;
  }
  savedEditCount = 0;
  resetPartsList();
  if (fallbackName) {
    engine.run(`name ${fallbackName}`);
  }
  refresh();
}

function appendText(text) {
  const succeeded = engine.open(text, true);
  refresh();
  showMessage(state.message, !succeeded);
}

function withoutEnding(fileName) {
  const dot = fileName.lastIndexOf(".");
  return dot > 0 ? fileName.slice(0, dot) : fileName;
}

async function openSample() {
  if (!(await mayLoseChanges())) {
    return;
  }
  const response = await fetch("drake-head.ember");
  openText(await response.text());
}

async function newDocument() {
  if (await mayLoseChanges()) {
    resetPartsList();
    run("new");
    savedEditCount = 0;
    refresh();
  }
}

async function openFile() {
  if (await mayLoseChanges()) {
    pickFile(DOCUMENT_ENDINGS, (name, text) => openText(text, withoutEnding(name)));
  }
}

async function openSaved(name) {
  if (!(await mayLoseChanges())) {
    return;
  }
  openText(await loadFromBrowser(name));
}

// Returns true if it worked.
async function save() {
  try {
    await saveInBrowser(state.documentName, engine.write());
    savedEditCount = state.editCount;
    refresh();
    showMessage("Saved in this browser. Use Save Copy to download a file.", false);
    return true;
  } catch (problem) {
    showMessage(`The browser refused to save: ${problem}. Use Save Copy to download a file instead.`, true);
    return false;
  }
}

async function saveAs() {
  const name = await askForName({
    title: "Save as",
    label: "Name",
    start: state.documentName,
    note: "Saved inside this browser. Use Save Copy to download a file.",
    confirmLabel: "Save",
  });
  if (name === null) {
    return;
  }
  run(`name ${name}`);
  await save();
}

function saveCopy() {
  download(`${state.documentName}${DOCUMENT_ENDING}`, engine.write());
}

// Lets someone choose models made by other 3D tools, and adds them to the document.
// A model can need files beside it, so several can be chosen at once.
function importModels() {
  const { formats, companionEndings } = engine.readFormats();
  const endings = formats.filter((format) => format.canImport).flatMap((format) => format.endings);
  const choices = [...endings, ...companionEndings].map((ending) => `.${ending}`);
  pickFiles(choices.join(","), addModels);
}

// Adds the parts of every model among the files. Each file is { name, bytes }.
function addModels(files) {
  try {
    const succeeded = engine.importFiles(files);
    refresh();
    showMessage(state.message, !succeeded);
  } catch (problem) {
    // The engine stops with an error if a file breaks one of its readers. The
    // document isn't touched before a file has been read, so work can go on.
    console.error(problem);
    showMessage("This file is damaged, or uses something that isn't supported.", true);
  }
}

// Lets someone drag models from the computer onto the view to import them.
function connectFileDrop() {
  const viewport = document.getElementById("viewport");
  const hint = document.getElementById("drop-hint");

  // Without this, a file dropped anywhere on the page would open in the browser
  // instead of the app, and unsaved work could be lost.
  document.addEventListener("dragover", (event) => {
    if (!event.dataTransfer.types.includes("Files")) {
      return;
    }
    event.preventDefault();
    // The browser keeps the names of the files secret until they are dropped, so
    // the hint shows for every kind of file.
    const isOverView = viewport.contains(event.target);
    event.dataTransfer.dropEffect = isOverView ? "copy" : "none";
    hint.hidden = !isOverView;
  });

  document.addEventListener("dragleave", (event) => {
    // This also happens when moving from one thing in the view to another.
    if (!viewport.contains(event.relatedTarget)) {
      hint.hidden = true;
    }
  });

  document.addEventListener("drop", async (event) => {
    hint.hidden = true;
    const files = Array.from(event.dataTransfer.files);
    if (files.length === 0) {
      return;
    }
    event.preventDefault();
    if (!viewport.contains(event.target)) {
      return;
    }
    let contents = [];
    try {
      contents = await readFiles(files);
    } catch (problem) {
      // Happens when one of them is a folder.
      console.error(problem);
      showMessage("This can't be read. Drop the files themselves, not a folder.", true);
      return;
    }
    addModels(contents);
  });
}

function openExportDialog() {
  if (state.parts.length > 0) {
    const formats = engine.readFormats().formats.filter((format) => format.canExport);
    showExportDialog(formats, exportModel);
  }
}

// Returns why it failed, or empty text if it worked.
function exportModel(ending, choices) {
  let files = null;
  try {
    files = engine.exportFiles(ending, state.documentName, choices);
  } catch (problem) {
    console.error(problem);
    return "This model can't be exported in this format.";
  }
  if (files === null) {
    refresh();
    return state.message;
  }
  for (const file of files) {
    download(file.name, file.bytes);
  }
  const names = files.map((file) => file.name);
  showMessage(`Exported ${names.join(" and ")}`, false);
  return "";
}

// ----- Menus -----

async function readFileRows() {
  const savedNames = await listSavedNames().catch(() => []);
  const recentRows = savedNames.map((name) => ({ label: String(name), action: () => openSaved(name) }));
  return [
    { label: "New", rows: [{ label: "Empty", action: newDocument }, { label: "Drake head sample", action: openSample }] },
    { label: "Open...", shortcut: shortcutText("open"), action: openFile },
    { label: "Open Recent", rows: recentRows },
    "line",
    { label: "Save", shortcut: shortcutText("save"), action: save },
    { label: "Save As...", shortcut: shortcutText("save-as"), action: saveAs },
    { label: "Save Copy...", action: saveCopy },
    "line",
    { label: "Link..." },
    { label: "Append...", action: () => pickFile(DOCUMENT_ENDINGS, (name, text) => appendText(text)) },
    "line",
    { label: "Project" },
    "line",
    { label: "Import...", action: importModels },
    {
      label: "Export...",
      shortcut: shortcutText("export"),
      action: state.parts.length > 0 ? openExportDialog : undefined,
    },
    "line",
    { label: "Defaults" },
  ];
}

// A menu row that runs a command, or is greyed out when it can't be used.
// `actionId` is its name in shortcuts.json.
function commandRow(label, command, canUse, actionId) {
  if (!canUse) {
    return { label: label };
  }
  return { label: label, shortcut: shortcutText(actionId), action: () => run(command) };
}

const MENU_NAMES = ["File", "Edit", "View", "Select", "Mesh", "Sculpt", "Help"];

function buildMenus() {
  const menus = MENU_NAMES.map((name) => ({
    label: name,
    readRows: async () => {
      const allMenus = await readMenuRows();
      return allMenus.find((menu) => menu.label === name).rows;
    },
  }));
  buildMenuBar(document.getElementById("menus"), menus);
  buildMenuBar(document.getElementById("all-menus"), [{ label: "Menu", icon: "menu", readRows: readMenuRows }]);
  connectMenus();
}

async function readMenuRows() {
  const hasPart = () => state.parts.length > 0;
  const hasFaces = () => state.selectedFaceCount > 0;
  return [
    { label: "File", rows: await readFileRows() },
    {
      label: "Edit",
      rows: [
        commandRow("Undo", "undo", state.canUndo, "undo"),
        commandRow("Redo", "redo", state.canRedo, "redo"),
        "line",
        commandRow("Duplicate part", "part duplicate", hasPart(), "part-duplicate"),
        commandRow("Delete part", "part delete", hasPart(), "part-delete"),
        { label: "Group parts...", shortcut: shortcutText("part-group"), action: hasPart() ? groupParts : undefined },
        "line",
        { label: "Preferences...", shortcut: shortcutText("preferences"), action: () => showPreferences() },
        { label: "Keyboard Shortcuts...", action: () => showPreferences("keyboard") },
      ],
    },
    {
      label: "View",
      rows: [
        commandRow("Show all", "view frame", true, "view-frame"),
        commandRow("Show active part", "view focus", hasPart(), "view-focus"),
        "line",
        commandRow("Three-quarter", "view home", true, "view-home"),
        commandRow("Front", "view front", true, "view-front"),
        commandRow("Back", "view back", true, "view-back"),
        commandRow("Right", "view right", true, "view-right"),
        commandRow("Left", "view left", true, "view-left"),
        commandRow("Top", "view top", true, "view-top"),
        commandRow("Bottom", "view bottom", true, "view-bottom"),
        commandRow("Opposite", "view opposite", true, "view-opposite"),
        "line",
        {
          label: settings.showsSideViews ? "Hide side views" : "Show side views",
          shortcut: shortcutText("side-views"),
          action: toggleSideViews,
        },
        {
          label: "Theme",
          rows: THEME_CHOICES.map(([theme, label]) => ({
            label: label,
            isChosen: theme === readChosenTheme(),
            action: () => chooseTheme(theme),
          })),
        },
      ],
    },
    {
      label: "Select",
      rows: [
        commandRow("All faces", "select all", hasPart(), "select-all"),
        commandRow("None", "select none", hasPart(), "select-none"),
        commandRow("Invert", "select invert", hasPart(), "select-invert"),
        commandRow("Grow", "select grow", hasFaces(), "select-grow"),
      ],
    },
    {
      label: "Mesh",
      rows: [
        commandRow("Extrude faces", `face extrude ${settings.extrudeDistance}`, hasFaces(), "face-extrude"),
        commandRow("Inset faces", `face inset ${settings.insetAmount}`, hasFaces(), "face-inset"),
        commandRow("Delete faces", "face delete", hasFaces(), "face-delete"),
        "line",
        commandRow("Subdivide", "mesh subdivide", hasPart(), "mesh-subdivide"),
        commandRow("Relax", "mesh relax", hasPart(), "mesh-relax"),
        commandRow("Mirror", "mesh mirror", hasPart(), "mesh-mirror"),
      ],
    },
    {
      label: "Sculpt",
      rows: [
        commandRow("Invert mask", "mask invert", hasPart(), "mask-invert"),
        commandRow("Clear mask", "mask clear", hasPart(), "mask-clear"),
      ],
    },
    { label: "Help", rows: [{ label: "Controls", action: showControls }] },
  ];
}

function groupParts() {
  groupPickedParts(run, state);
}

function showControls() {
  const rows = [
    ["Orbit", "Right drag, drag empty space, or drag the ball in the corner"],
    ["Pan", "Shift + right drag"],
    ["Zoom toward the pointer", "Wheel, or pinch on a trackpad"],
    ["Look along an axis", "Click it on the ball in the corner of the view"],
    ["Compare old and new faces", "Drag the line in the Topology split view"],
    ["Move, rotate, scale", "Choose the tool, then drag one of its handles"],
    ["Even steps", "Hold Ctrl while dragging a handle"],
    ["Select more parts or faces", "Shift + click"],
    ["Select a row of parts in the list", "Click the first, then Shift + click the last"],
    ["Rename a part or a group", "Double-click it in the list"],
    ["Carve instead of add", "Hold Ctrl while sculpting"],
    ["Smooth", "Hold Shift while sculpting"],
    ["Import a 3D file", "Drag it from your computer onto the view"],
    ["Keyboard shortcuts", "Edit menu, Keyboard Shortcuts"],
    ["Zoom, orbit and other choices", "Edit menu, Preferences"],
  ];
  const list = document.getElementById("controls-list");
  list.replaceChildren();
  for (const [action, keys] of rows) {
    list.append(element("dt", "", action), element("dd", "", keys));
  }
  document.getElementById("controls-dialog").showModal();
}

// ----- The view -----

// Decides which views are on screen and where they go. The side views have their
// own places in the right panel.
function placeRegions() {
  const UV_SHARE = 0.56;
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  const divider = document.getElementById("view-divider");
  const isUvWorkspace = state.workspace === "uv";
  divider.hidden = !isUvWorkspace;
  if (isUvWorkspace) {
    const uvWidth = Math.round(width * UV_SHARE);
    divider.style.left = `${uvWidth}px`;
    regions = [
      { kind: "uv", x: 0, y: 0, width: uvWidth, height: height },
      { kind: "scene", view: 0, x: uvWidth + 1, y: 0, width: width - uvWidth - 1, height: height },
    ];
  } else {
    regions = [{ kind: "scene", view: 0, x: 0, y: 0, width: width, height: height }];
  }

  const main = regions.find((region) => region.kind === "scene" && region.view === 0);
  engine.setViewSize(main.width, main.height);
  const uvRegion = regions.find((region) => region.kind === "uv");
  if (uvRegion !== undefined) {
    engine.setUvViewSize(uvRegion.width, uvRegion.height);
  }

  document.getElementById("drag-readout").style.left = `${main.x + main.width / 2}px`;
  placeSplitLine(main);

  const note = document.getElementById("empty-note");
  let noteText = "";
  let noteRegion = main;
  if (state.parts.length === 0) {
    noteText = "This document is empty. Add a part from the Model tab, open a file, or drop a 3D file here.";
  } else if (state.workspace === "uv" && state.uv === undefined) {
    noteText = `${state.parts[state.activePart].name} has no layout yet. Press Unwrap to make one.`;
    noteRegion = uvRegion;
  }
  note.hidden = noteText === "";
  note.textContent = noteText;
  note.style.left = `${noteRegion.x + noteRegion.width / 2}px`;
}

// Shows the line between the original and the projected faces.
function placeSplitLine(main) {
  const LABEL_GAP = 10;
  const isSplit = state.newCage !== undefined && state.compare === "split";
  const line = document.getElementById("split-line");
  const originalLabel = document.getElementById("original-label");
  const projectedLabel = document.getElementById("projected-label");
  line.hidden = !isSplit;
  originalLabel.hidden = !isSplit;
  projectedLabel.hidden = !isSplit;
  if (!isSplit) {
    return;
  }
  const lineX = main.x + main.width * settings.splitShare;
  line.style.left = `${lineX}px`;
  line.setAttribute("aria-valuenow", String(Math.round(settings.splitShare * 100)));
  originalLabel.textContent = `Original \u00b7 ${formatCount(state.cage.faces)} faces`;
  originalLabel.style.left = `${lineX - LABEL_GAP}px`;
  projectedLabel.textContent = `Projected \u00b7 ${formatCount(state.newCage.faces)} faces`;
  projectedLabel.style.left = `${lineX + LABEL_GAP}px`;
}

function moveSplitLine(share) {
  // Keeps the line inside the view, where it can still be grabbed.
  const NEAREST_TO_EDGE = 0.03;
  settings.splitShare = Math.min(Math.max(share, NEAREST_TO_EDGE), 1 - NEAREST_TO_EDGE);
  refresh();
}

function connectSplitLine() {
  const KEY_STEP = 0.02;
  const line = document.getElementById("split-line");
  line.addEventListener("pointerdown", (event) => line.setPointerCapture(event.pointerId));
  line.addEventListener("pointermove", (event) => {
    if (!line.hasPointerCapture(event.pointerId)) {
      return;
    }
    const main = regions.find((region) => region.kind === "scene" && region.view === 0);
    moveSplitLine(placeInRegion(event, main).x / main.width);
  });
  line.addEventListener("keydown", (event) => {
    if (event.key === "ArrowLeft") {
      moveSplitLine(settings.splitShare - KEY_STEP);
    } else if (event.key === "ArrowRight") {
      moveSplitLine(settings.splitShare + KEY_STEP);
    }
  });
}

// Shows what a gizmo drag has done so far, in the panel and below the model.
function showDrag() {
  const drag = engine.readDrag();
  const readout = document.getElementById("drag-readout");
  readout.hidden = drag === null;
  if (drag !== null) {
    readout.textContent = drag.text;
    refreshDraggedControls(drag);
  }
}

// The side views that can be seen, with the canvas that each is drawn in.
function findSideViews() {
  if (!settings.showsSideViews) {
    return [];
  }
  const canvases = Array.from(document.querySelectorAll(".side-views canvas"));
  return canvases.map((sideCanvas) => ({ view: Number(sideCanvas.dataset.view), canvas: sideCanvas }));
}

let lastFrameTime = 0;
let wasTurning = false;

function drawWhenNeeded(time) {
  const isTurning = engine.stepCamera((time - lastFrameTime) / 1000);
  lastFrameTime = time;
  // Also draw once after the turn has ended, to show where it stopped.
  if (isTurning || wasTurning) {
    needsDrawing = true;
  }
  wasTurning = isTurning;

  if (needsDrawing) {
    needsDrawing = false;
    navigationBall.update(engine.readAxesOnScreen());
    showDrag();
    const isUvWorkspace = state.workspace === "uv";
    renderer.draw(regions, findSideViews(), {
      shading: SHADING[settings.shading],
      showsWires: settings.showsWires,
      showsChecker: isUvWorkspace && settings.showsChecker && state.uv !== undefined && state.colorBy === "material",
      showsUvChecker: settings.showsUvChecker,
      showsSeams: isUvWorkspace && settings.showsSeams,
      changeCount: state.changeCount,
      splitShare: settings.splitShare,
      theme: readShownTheme(),
      // Parts are only picked in the Model workspace. The others work on the active part.
      selectedParts: state.workspace === "model" ? state.selectedParts : [],
    });
  }
  requestAnimationFrame(drawWhenNeeded);
}

// ----- Pointer -----

function findRegion(event) {
  const box = canvas.getBoundingClientRect();
  const x = event.clientX - box.left;
  const y = event.clientY - box.top;
  return regions.find((region) => {
    return x >= region.x && x < region.x + region.width && y >= region.y && y < region.y + region.height;
  });
}

function placeInRegion(event, region) {
  const box = canvas.getBoundingClientRect();
  return { x: event.clientX - box.left - region.x, y: event.clientY - box.top - region.y };
}

function readHeldKeys(event) {
  let keys = 0;
  if (event.shiftKey) {
    keys += 1;
  }
  if (event.ctrlKey) {
    keys += 2;
  }
  if (event.altKey) {
    keys += 4;
  }
  return keys;
}

function connectPointer() {
  canvas.addEventListener("contextmenu", (event) => event.preventDefault());

  canvas.addEventListener("pointerdown", (event) => {
    const region = findRegion(event);
    if (region === undefined) {
      return;
    }
    canvas.focus();
    canvas.setPointerCapture(event.pointerId);
    dragRegion = region;
    const place = placeInRegion(event, region);
    const isMainButton = event.button === 0;
    if (region.kind === "uv") {
      engine.uvPointerDown(place.x, place.y, isMainButton);
    } else {
      engine.pointerDown(place.x, place.y, isMainButton, readHeldKeys(event));
    }
    refresh();
  });

  canvas.addEventListener("pointermove", (event) => {
    const region = dragRegion === null ? findRegion(event) : dragRegion;
    if (region === undefined) {
      return;
    }
    const place = placeInRegion(event, region);
    if (region.kind === "uv") {
      if (dragRegion === null) {
        return;
      }
      engine.uvPointerMove(place.x, place.y);
      state = engine.readState();
      needsDrawing = true;
      return;
    }
    // The panels are updated when the drag ends. Doing it for every movement
    // would make the view lag behind the pointer.
    const mustDraw = engine.pointerMove(place.x, place.y, readHeldKeys(event));
    if (mustDraw) {
      needsDrawing = true;
    }
  });

  function endDrag() {
    if (dragRegion === null) {
      return;
    }
    if (dragRegion.kind === "uv") {
      engine.uvPointerUp();
    } else {
      engine.pointerUp();
    }
    dragRegion = null;
    refresh();
  }
  canvas.addEventListener("pointerup", endDrag);
  canvas.addEventListener("pointercancel", endDrag);
  canvas.addEventListener("pointerleave", () => {
    if (engine.pointerLeave()) {
      needsDrawing = true;
    }
  });

  canvas.addEventListener("wheel", (event) => {
    event.preventDefault();
    const region = findRegion(event);
    // Pinching on a trackpad arrives as small wheel steps with Control held.
    const isPinch = event.ctrlKey;
    let speed = (isPinch ? 0.01 : 0.0016) * readPreference("zoomSpeed");
    if (readPreference("reversesScroll") && !isPinch) {
      speed = -speed;
    }
    const factor = Math.exp(event.deltaY * speed);
    let pointer = null;
    if (region !== undefined && readPreference("zoomsToPointer")) {
      pointer = placeInRegion(event, region);
    }
    if (region !== undefined && region.kind === "uv") {
      engine.uvZoom(factor, pointer);
    } else {
      engine.zoom(factor, pointer);
    }
    needsDrawing = true;
  }, { passive: false });
}

// ----- Keyboard -----

// What each "app" action in shortcuts.json does. The others are engine commands.
const APP_ACTIONS = {
  new: newDocument,
  open: openFile,
  save: save,
  saveAs: saveAs,
  export: openExportDialog,
  openPreferences: () => showPreferences(),
  groupParts: groupParts,
  toggleSideViews: toggleSideViews,
  toggleTheme: toggleTheme,
  extrude: () => run(`face extrude ${settings.extrudeDistance}`),
  inset: () => run(`face inset ${settings.insetAmount}`),
};

function connectKeyboard() {
  document.addEventListener("keydown", (event) => {
    const isTyping = event.target.matches("input:not([type=range]):not([type=checkbox])");
    const isDialogOpen = document.querySelector("dialog[open]") !== null;
    if (isTyping || isDialogOpen || dragRegion !== null) {
      return;
    }
    const keys = readKeys(event);
    const isInView = document.activeElement === canvas || document.activeElement === document.body;
    if (keys === null || (KEYS_USED_BY_CONTROLS.includes(keys) && !isInView)) {
      return;
    }
    const action = findAction(keys, state.workspace);
    if (action === undefined) {
      return;
    }
    event.preventDefault();
    if (action.command !== undefined) {
      run(action.command);
    } else {
      APP_ACTIONS[action.app]();
    }
  });
}

// ----- Starting up -----

async function openFirstDocument() {
  const startDocument = readPreference("startDocument");
  if (startDocument === "empty") {
    return;
  }
  const lastName = readLastDocumentName();
  if (startDocument === "last" && lastName !== null) {
    const text = await loadFromBrowser(lastName).catch(() => undefined);
    if (text !== undefined) {
      openText(text);
      return;
    }
  }
  await openSample();
}

async function start() {
  engine = await loadEngine("ember_engine.wasm");
  await loadShortcuts(() => refresh());
  renderer = new Renderer(canvas, engine);
  sendPreferencesToEngine();
  useSavedGrid();
  onPreferenceChange(usePreference);
  state = engine.readState();

  const tabs = document.getElementById("workspace-tabs");
  for (const [name, label] of WORKSPACES) {
    const tab = button(label, () => run(`workspace ${name}`), { className: "tab" });
    tab.dataset.workspace = name;
    tabs.append(tab);
  }
  buildMenus();
  connectCloseButtons();
  connectPreferencesDialog({ run, settings, toggleSideViews, readState: () => state });
  connectExportDialog();
  connectSplitLine();
  navigationBall = new NavigationBall(
    document.getElementById("navigation-ball"),
    (across, down) => {
      engine.orbit(across, down);
      needsDrawing = true;
    },
    (view) => run(`view ${view}`),
  );
  showWorkspace();
  useTheme();
  onThemeChange(useTheme);
  await openFirstDocument();
  connectPointer();
  connectFileDrop();
  connectKeyboard();
  new ResizeObserver(refresh).observe(canvas);
  window.addEventListener("beforeunload", (event) => {
    if (hasUnsavedChanges()) {
      event.preventDefault();
    }
  });
  requestAnimationFrame(drawWhenNeeded);
}

start().catch((problem) => {
  document.getElementById("empty-note").hidden = false;
  document.getElementById("empty-note").style.left = "50%";
  document.getElementById("empty-note").textContent = `Ember Model could not start. ${problem.message}`;
  throw problem;
});
