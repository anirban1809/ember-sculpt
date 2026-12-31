// Starts the web app and connects its pieces: the engine, the drawing, the
// panels, the menus, the pointer and the keyboard.

import { FORMATS, loadEngine } from "./engine.js";
import { Renderer, SHADING } from "./renderer.js";
import { button, element, formatCount, group, refreshControls } from "./controls.js";
import { buildPanels } from "./panels.js";
import { buildMenuBar } from "./menus.js";
import { NavigationBall } from "./navigation-ball.js";
import {
  connectShortcutsDialog, findAction, KEYS_USED_BY_CONTROLS, loadShortcuts, readKeys, shortcutText, showShortcutsDialog,
  withShortcut,
} from "./shortcuts.js";
import { download, listSavedNames, loadFromBrowser, pickFile, readLastDocumentName, saveInBrowser } from "./storage.js";

const WORKSPACES = [["model", "Model"], ["sculpt", "Sculpt"], ["topology", "Topology"], ["uv", "UV Layout"]];
const SIDE_VIEWS = [[1, "Front"], [2, "Right"], [3, "Top"]];
const SIDE_VIEW_WIDTH = 230;
// Below this width the side views would squeeze the main view too much.
const NARROWEST_WITH_SIDE_VIEWS = 760;
const MESSAGE_SECONDS = 5;
const SIDE_VIEWS_KEY = "ember-model-shows-side-views";
const NAVIGATION_BALL_WIDTH = 92;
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
  otherPart: -1,
  repeatCenter: -1,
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
  showMessage(state.message, !succeeded);
  return succeeded;
}

function refresh() {
  state = engine.readState();
  refreshControls(state);
  document.getElementById("document-name").textContent = state.documentName;
  document.getElementById("save-status").textContent = hasUnsavedChanges() ? "Not saved" : "Saved in this browser";
  document.getElementById("status-help").textContent = readStatusHelp();
  const readout = document.getElementById("drag-readout");
  readout.hidden = state.dragDescription === "";
  readout.textContent = state.dragDescription;
  const activePart = state.parts[state.activePart];
  let totalFaces = 0;
  for (const part of state.parts) {
    totalFaces += part.faces;
  }
  const facts = [`Parts ${state.parts.length}`, `Faces ${formatCount(totalFaces)}`];
  if (activePart !== undefined) {
    facts.unshift(activePart.name);
  }
  if (state.selectedFaceCount > 0) {
    facts.push(`Selected ${formatCount(state.selectedFaceCount)}`);
  }
  document.getElementById("status-facts").textContent = facts.join(" \u00b7 ");
  for (const tab of document.querySelectorAll("#workspace-tabs button")) {
    tab.setAttribute("aria-pressed", String(tab.dataset.workspace === state.workspace));
  }
  placeRegions();
  needsDrawing = true;
}

// What the mouse and the most useful keys do in this workspace.
function readStatusHelp() {
  let parts = [];
  if (state.workspace === "model") {
    parts = ["Click: select", "Drag a handle: change", "Drag elsewhere: orbit", "Shift + right drag: pan", "Wheel: zoom"];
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
  // Wires help when rebuilding faces, but hide the shape elsewhere.
  settings.showsWires = state.workspace === "topology";
  settings.shading = state.workspace === "model" ? "lit" : "clay";
  buildPanels(state.workspace, { run, settings, changeSetting, exportObj });
  buildShadingChoice();
  refresh();
  if (state.workspace === "uv") {
    // Only now does the engine know the size of the layout view.
    engine.run("uv frame");
  }
}

function changeSetting(name, value) {
  settings[name] = value;
  refreshControls(state);
  updateShadingChoice();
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

// ----- Files -----

function hasUnsavedChanges() {
  return state.editCount !== savedEditCount;
}

function mayLoseChanges() {
  if (!hasUnsavedChanges()) {
    return true;
  }
  return window.confirm(`"${state.documentName}" has changes that aren't saved. Continue without saving?`);
}

// Opening a document starts its edit count again from zero.
function openText(text, format, fallbackName) {
  if (!engine.open(text, format, false)) {
    refresh();
    showMessage(state.message, true);
    return;
  }
  savedEditCount = 0;
  if (fallbackName) {
    engine.run(`name ${fallbackName}`);
  }
  refresh();
}

function appendText(text, format) {
  const succeeded = engine.open(text, format, true);
  refresh();
  showMessage(state.message, !succeeded);
}

function withoutEnding(fileName) {
  const dot = fileName.lastIndexOf(".");
  return dot > 0 ? fileName.slice(0, dot) : fileName;
}

async function openSample() {
  if (!mayLoseChanges()) {
    return;
  }
  const response = await fetch("drake-head.ember");
  openText(await response.text(), FORMATS.ember);
}

function newDocument() {
  if (mayLoseChanges()) {
    run("new");
    savedEditCount = 0;
    refresh();
  }
}

function openFile() {
  if (mayLoseChanges()) {
    pickFile(DOCUMENT_ENDINGS, (name, text) => openText(text, FORMATS.ember, withoutEnding(name)));
  }
}

async function openSaved(name) {
  if (!mayLoseChanges()) {
    return;
  }
  openText(await loadFromBrowser(name), FORMATS.ember);
}

async function save() {
  try {
    await saveInBrowser(state.documentName, engine.write(FORMATS.ember));
    savedEditCount = state.editCount;
    refresh();
    showMessage("Saved in this browser. Use Save Copy to download a file.", false);
  } catch (problem) {
    showMessage(`The browser refused to save: ${problem}. Use Save Copy to download a file instead.`, true);
  }
}

async function saveAs() {
  const name = window.prompt("Save as", state.documentName);
  if (name === null || name.trim() === "") {
    return;
  }
  run(`name ${name}`);
  await save();
}

function saveCopy() {
  download(`${state.documentName}${DOCUMENT_ENDING}`, engine.write(FORMATS.ember));
}

function exportObj() {
  download(`${state.documentName}.obj`, engine.write(FORMATS.obj));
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
    { label: "Append...", action: () => pickFile(DOCUMENT_ENDINGS, (name, text) => appendText(text, FORMATS.ember)) },
    "line",
    { label: "Project" },
    "line",
    { label: "Import", rows: [{ label: "OBJ...", action: () => pickFile(".obj", (name, text) => appendText(text, FORMATS.obj)) }] },
    { label: "Export", rows: [{ label: "OBJ...", shortcut: shortcutText("export-obj"), action: exportObj }] },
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

function buildMenus() {
  const hasPart = () => state.parts.length > 0;
  const hasFaces = () => state.selectedFaceCount > 0;
  buildMenuBar(document.getElementById("menus"), [
    { label: "File", readRows: readFileRows },
    {
      label: "Edit",
      readRows: () => [
        commandRow("Undo", "undo", state.canUndo, "undo"),
        commandRow("Redo", "redo", state.canRedo, "redo"),
        "line",
        commandRow("Duplicate part", "part duplicate", hasPart(), "part-duplicate"),
        commandRow("Delete part", "part delete", hasPart(), "part-delete"),
        "line",
        { label: "Keyboard Shortcuts...", action: showShortcutsDialog },
      ],
    },
    {
      label: "View",
      readRows: () => [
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
      ],
    },
    {
      label: "Select",
      readRows: () => [
        commandRow("All faces", "select all", hasPart(), "select-all"),
        commandRow("None", "select none", hasPart(), "select-none"),
        commandRow("Invert", "select invert", hasPart(), "select-invert"),
        commandRow("Grow", "select grow", hasFaces(), "select-grow"),
      ],
    },
    {
      label: "Mesh",
      readRows: () => [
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
      readRows: () => [
        commandRow("Invert mask", "mask invert", hasPart(), "mask-invert"),
        commandRow("Clear mask", "mask clear", hasPart(), "mask-clear"),
      ],
    },
    { label: "Help", readRows: () => [{ label: "Controls", action: showControls }] },
  ]);
}

function showControls() {
  const rows = [
    ["Orbit", "Right drag, drag empty space, or drag the ball in the corner"],
    ["Pan", "Shift + right drag"],
    ["Zoom", "Wheel, or pinch on a trackpad"],
    ["Look along an axis", "Click it on the ball in the corner of the view"],
    ["Compare old and new faces", "Drag the line in the Topology split view"],
    ["Move, rotate, scale", "Choose the tool, then drag one of its handles"],
    ["Even steps", "Hold Ctrl while dragging a handle"],
    ["Add to a face selection", "Shift + click"],
    ["Carve instead of add", "Hold Ctrl while sculpting"],
    ["Smooth", "Hold Shift while sculpting"],
    ["Keyboard shortcuts", "Edit menu, Keyboard Shortcuts"],
  ];
  const list = document.getElementById("controls-list");
  list.replaceChildren();
  for (const [action, keys] of rows) {
    list.append(element("dt", "", action), element("dd", "", keys));
  }
  document.getElementById("controls-dialog").showModal();
}

// ----- The view -----

let shadingButtons = [];

function buildShadingChoice() {
  const holder = document.getElementById("shading-choice");
  holder.replaceChildren();
  shadingButtons = [];
  const row = group("segments");
  for (const name of Object.keys(SHADING)) {
    const label = name[0].toUpperCase() + name.slice(1);
    const choice = button(label, () => changeSetting("shading", name), { className: "segment" });
    shadingButtons.push([name, choice]);
    row.append(choice);
  }
  holder.append(row);
  updateShadingChoice();
}

function updateShadingChoice() {
  for (const [name, choice] of shadingButtons) {
    choice.setAttribute("aria-pressed", String(settings.shading === name));
  }
}

// Decides which views are on screen and where they go.
function placeRegions() {
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  const labels = [];
  regions = [];

  if (state.workspace === "uv") {
    const uvWidth = Math.round(width * 0.56);
    regions.push({ kind: "uv", x: 0, y: 0, width: uvWidth, height: height });
    regions.push({ kind: "scene", view: 0, x: uvWidth + 1, y: 0, width: width - uvWidth - 1, height: height });
    labels.push(["Layout", 0, 0]);
  } else {
    const showsSideViews = settings.showsSideViews && width >= NARROWEST_WITH_SIDE_VIEWS;
    const mainWidth = showsSideViews ? width - SIDE_VIEW_WIDTH - 1 : width;
    regions.push({ kind: "scene", view: 0, x: 0, y: 0, width: mainWidth, height: height });
    labels.push(["Perspective", 0, 0]);
    if (showsSideViews) {
      const sideHeight = height / SIDE_VIEWS.length;
      for (let index = 0; index < SIDE_VIEWS.length; index += 1) {
        const [view, name] = SIDE_VIEWS[index];
        const y = Math.round(sideHeight * index);
        const bottom = Math.round(sideHeight * (index + 1));
        const gap = index < SIDE_VIEWS.length - 1 ? 1 : 0;
        regions.push({ kind: "scene", view: view, x: mainWidth + 1, y: y, width: SIDE_VIEW_WIDTH, height: bottom - y - gap });
        labels.push([name, mainWidth + 1, y]);
      }
    }
  }

  const holder = document.getElementById("view-labels");
  holder.replaceChildren();
  for (const [text, x, y] of labels) {
    const label = element("span", "", text);
    label.style.left = `${x + 8}px`;
    label.style.top = `${y + 8}px`;
    holder.append(label);
  }
  for (const region of regions) {
    // Thin dark lines between the views.
    const edge = element("i");
    edge.style.left = `${region.x + region.width}px`;
    edge.style.top = `${region.y}px`;
    edge.style.width = "1px";
    edge.style.height = `${region.height}px`;
    const floor = element("i");
    floor.style.left = `${region.x}px`;
    floor.style.top = `${region.y + region.height}px`;
    floor.style.width = `${region.width}px`;
    floor.style.height = "1px";
    holder.append(edge, floor);
  }

  const main = regions.find((region) => region.kind === "scene" && region.view === 0);
  engine.setViewSize(main.width, main.height);
  const uvRegion = regions.find((region) => region.kind === "uv");
  if (uvRegion !== undefined) {
    engine.setUvViewSize(uvRegion.width, uvRegion.height);
  }

  const shadingChoice = document.getElementById("shading-choice");
  shadingChoice.style.left = `${main.x + Math.max(110, main.width / 2 - 116)}px`;
  const isSideViewChoicePossible = state.workspace !== "uv" && width >= NARROWEST_WITH_SIDE_VIEWS;
  const sideViewsButton = document.getElementById("side-views-button");
  sideViewsButton.hidden = !isSideViewChoicePossible;
  sideViewsButton.textContent = settings.showsSideViews ? "Hide views \u203a" : "\u2039 Show views";
  sideViewsButton.title = withShortcut("Front, right and top views", "side-views");
  const rightEdge = canvas.clientWidth - main.x - main.width;
  sideViewsButton.style.right = `${rightEdge + 8}px`;
  document.getElementById("navigation-ball").style.left = `${main.x + main.width - NAVIGATION_BALL_WIDTH - 8}px`;
  document.getElementById("drag-readout").style.left = `${main.x + main.width / 2}px`;
  placeSplitLine(main);

  const note = document.getElementById("empty-note");
  let noteText = "";
  let noteRegion = main;
  if (state.parts.length === 0) {
    noteText = "This document is empty. Add a part from the Model tab, or open a file.";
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
    const isUvWorkspace = state.workspace === "uv";
    renderer.draw(regions, {
      shading: SHADING[settings.shading],
      showsWires: settings.showsWires,
      showsChecker: isUvWorkspace && settings.showsChecker && state.uv !== undefined && state.colorBy === "material",
      showsUvChecker: settings.showsUvChecker,
      showsSeams: isUvWorkspace && settings.showsSeams,
      changeCount: state.changeCount,
      splitShare: settings.splitShare,
      // Parts are only picked in the Model workspace. The others work on the active part.
      selectedPart: state.workspace === "model" && state.parts.length > 0 && state.isPartSelected ? state.activePart : -1,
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
    if (region.kind === "scene" && region.view !== 0) {
      const names = { 1: "front", 2: "right", 3: "top" };
      run(`view ${names[region.view]}`);
      return;
    }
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
    } else if (region.view === 0) {
      engine.pointerMove(place.x, place.y, readHeldKeys(event));
      const mayBeUsingGizmo = dragRegion !== null && state.workspace === "model" && state.tool !== "select";
      if (mayBeUsingGizmo) {
        // Keeps the numbers in the panel and below the model up to date.
        refresh();
      }
    } else {
      engine.pointerLeave();
    }
    needsDrawing = true;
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
    engine.pointerLeave();
    needsDrawing = true;
  });

  canvas.addEventListener("wheel", (event) => {
    event.preventDefault();
    const region = findRegion(event);
    // Pinching on a trackpad arrives as small wheel steps with Control held.
    const speed = event.ctrlKey ? 0.01 : 0.0016;
    const factor = Math.exp(event.deltaY * speed);
    if (region !== undefined && region.kind === "uv") {
      engine.uvZoom(factor);
    } else {
      engine.zoom(factor);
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
  exportObj: exportObj,
  toggleSideViews: toggleSideViews,
  extrude: () => run(`face extrude ${settings.extrudeDistance}`),
  inset: () => run(`face inset ${settings.insetAmount}`),
};

function connectKeyboard() {
  document.addEventListener("keydown", (event) => {
    const isTyping = event.target.matches("input:not([type=range]):not([type=checkbox]), select");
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
  const lastName = readLastDocumentName();
  if (lastName !== null) {
    const text = await loadFromBrowser(lastName).catch(() => undefined);
    if (text !== undefined) {
      openText(text, FORMATS.ember);
      return;
    }
  }
  await openSample();
}

async function start() {
  engine = await loadEngine("ember_engine.wasm");
  await loadShortcuts(() => refresh());
  renderer = new Renderer(canvas, engine);
  state = engine.readState();

  const tabs = document.getElementById("workspace-tabs");
  for (const [name, label] of WORKSPACES) {
    const tab = button(label, () => run(`workspace ${name}`), { className: "tab" });
    tab.dataset.workspace = name;
    tabs.append(tab);
  }
  buildMenus();
  connectShortcutsDialog();
  connectSplitLine();
  document.getElementById("side-views-button").addEventListener("click", toggleSideViews);
  navigationBall = new NavigationBall(
    document.getElementById("navigation-ball"),
    (across, down) => {
      engine.orbit(across, down);
      needsDrawing = true;
    },
    (view) => run(`view ${view}`),
  );
  showWorkspace();
  await openFirstDocument();
  connectPointer();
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
