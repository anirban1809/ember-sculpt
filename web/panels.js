// The tools and settings shown for each workspace.

import {
  button, check, clearControls, dial, element, facts, formatCount, formatPercent, group, icon, iconButton, labelledRow,
  numberRow, onRefresh, section, sectionWithActions, segments, slider, wordButton,
} from "./controls.js";
import { dropdown, showChoice } from "./menus.js";
import { partsList } from "./parts-list.js";
import { SHADING } from "./renderer.js";
import { shortcutText, withShortcut } from "./shortcuts.js";
import { readShownTheme } from "./theme.js";

const BRUSHES = [
  "clay", "blob", "inflate", "scales", "move", "nudge", "twist", "pinch", "smooth", "flatten", "crease", "mask",
];

const TRANSFORM_TOOLS = ["select", "move", "rotate", "scale"];
const SHAPES = ["box", "sphere", "cylinder", "cone", "torus", "plane"];

// The units the floor grid can be measured in. The names match engine/src/grid.rs.
export const GRID_UNITS = ["mm", "cm", "m", "in", "ft"];
const MOST_GRID_LINES_EACH_SIDE = 100;
// The spacings that the grid's dial stops at. Any other number can be typed.
const GRID_SPACINGS = [
  0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 50, 100, 200, 500, 1000,
];
// The ways to draw surfaces, as [value, label] pairs.
export const SHADING_CHOICES = Object.keys(SHADING).map((name) => [name, withCapital(name)]);
// The front, right and top views, with their numbers in the engine.
const SIDE_VIEWS = [[1, "Front"], [2, "Right"], [3, "Top"]];

function withCapital(word) {
  return word[0].toUpperCase() + word.slice(1);
}

function readActivePart(state) {
  return state.parts[state.activePart];
}

function hasPart(state) {
  return state.parts.length > 0;
}

function hasFaces(state) {
  return state.selectedFaceCount > 0;
}

// A button in the left panel. Resting the pointer on it shows its name and its
// shortcut. Tools without a shortcut have an empty actionId.
function toolIcon(iconName, label, actionId, onClick, options = {}) {
  return iconButton(iconName, label, onClick, {
    ...options,
    hint: () => withShortcut(label, actionId),
  });
}

// A small heading with its tools below it, in the left panel.
function toolGroup(title, ...tools) {
  return group("tool-group", element("h4", "", title), group("icons", ...tools));
}

// `actions` comes from app.js: run(command), readState(), settings,
// changeSetting(name, value), openExportDialog(), toggleSideViews()
// and toggleTheme().
export function buildPanels(workspace, actions) {
  const left = document.getElementById("left-panel");
  const right = document.getElementById("right-panel");
  const faceTools = document.getElementById("face-tools");
  const common = document.getElementById("common-options");
  const viewOptions = document.getElementById("view-options");
  clearControls(left, right, faceTools, common, viewOptions);

  const { run } = actions;
  common.append(
    toolIcon("turn-left", "Undo", "undo", () => run("undo"), { isEnabled: (state) => state.canUndo }),
    toolIcon("turn-right", "Redo", "redo", () => run("redo"), { isEnabled: (state) => state.canRedo }),
    themeButton(actions.toggleTheme),
    button("Export", actions.openExportDialog, { className: "button is-main", isEnabled: hasPart }),
  );
  buildViewOptions(viewOptions, actions);

  // The list keeps its place while the settings below it scroll.
  const settingsStack = group("settings-stack");
  right.append(partsList(run, actions.readState), settingsStack);
  if (workspace === "model") {
    buildModelPanels(left, settingsStack, faceTools, actions);
  } else if (workspace === "sculpt") {
    buildSculptPanels(left, settingsStack, actions);
  } else if (workspace === "topology") {
    buildTopologyPanels(left, settingsStack, actions);
  } else {
    buildUvPanels(left, settingsStack, actions);
  }
}

// Shows a sun in the dark theme and a moon in the light one.
function themeButton(toggleTheme) {
  const readOtherTheme = () => (readShownTheme() === "dark" ? "light" : "dark");
  const result = toolIcon("theme-light", "Switch theme", "theme", toggleTheme, {});
  onRefresh(() => {
    result.replaceChildren(icon(`theme-${readOtherTheme()}`));
    result.title = withShortcut(`Switch to the ${readOtherTheme()} theme`, "theme");
  });
  return result;
}

// How the model is shown, in the bottom bar.
function buildViewOptions(container, actions) {
  const { run, settings, changeSetting } = actions;
  const viewButton = (label, command, actionId, isEnabled) => {
    const result = button(label, () => run(command), { className: "view-button", isEnabled: isEnabled });
    const shortcut = element("small");
    onRefresh(() => {
      shortcut.textContent = shortcutText(actionId);
    });
    result.append(shortcut);
    return result;
  };
  container.append(
    segments("Shading", SHADING_CHOICES, () => settings.shading, (name) => changeSetting("shading", name)),
    element("i", "divider"),
    button("Wires", () => changeSetting("showsWires", !settings.showsWires), {
      className: "view-button",
      hint: () => "Show the edges of the active part",
      isPressed: () => settings.showsWires,
    }),
    button("Infinite grid", () => run("grid infinite toggle"), {
      className: "view-button",
      isPressed: (state) => state.grid.isInfinite,
    }),
    viewButton("Show all", "view frame", "view-frame", () => true),
    viewButton("Show active", "view focus", "view-focus", hasPart),
  );
}

// ----- Model -----

function buildModelPanels(left, right, faceTools, actions) {
  const { run, settings, changeSetting } = actions;

  // The place of a part in the list, or -1 if it was deleted or is active.
  const findOtherPart = (state, id) => {
    const index = state.parts.findIndex((part) => part.id === id);
    return index === state.activePart ? -1 : index;
  };
  const combine = (label, how) => toolIcon(how, label, "", () => {
    run(`combine ${how} ${findOtherPart(actions.readState(), settings.otherPartId)} ${settings.combineDetail}`);
  }, {
    isEnabled: (state) => findOtherPart(state, settings.otherPartId) >= 0,
  });
  const repeat = () => {
    const centerPart = findOtherPart(actions.readState(), settings.repeatCenterId);
    const center = centerPart < 0 ? "scene" : centerPart;
    run(`repeat ${settings.copyCount} ${center}`);
  };

  const facesGroup = toolGroup(
    "Faces",
    toolIcon("extrude", "Extrude faces", "face-extrude", () => run(`face extrude ${settings.extrudeDistance}`), { isEnabled: hasFaces }),
    toolIcon("inset", "Inset faces", "face-inset", () => run(`face inset ${settings.insetAmount}`), { isEnabled: hasFaces }),
    toolIcon("delete", "Delete faces", "face-delete", () => run("face delete"), { isEnabled: hasFaces }),
  );
  left.append(
    toolGroup(
      "Pick",
      toolIcon("select-parts", "Parts", "select-mode", () => run("select mode part"), { isPressed: (state) => !state.isSelectingFaces }),
      toolIcon("select-faces", "Faces", "select-mode", () => run("select mode face"), { isPressed: (state) => state.isSelectingFaces }),
    ),
    toolGroup("Transform", ...TRANSFORM_TOOLS.map((name) => toolIcon(name, withCapital(name), `tool-${name}`, () => run(`tool ${name}`), {
      isPressed: (state) => state.tool === name,
    }))),
    facesGroup,
    toolGroup(
      "Handles",
      toolIcon("axes-global", "Line up with the scene", "axes-toggle", () => run("axes global"), { isPressed: (state) => state.axes === "global" }),
      toolIcon("axes-local", "Line up with the part", "axes-toggle", () => run("axes local"), { isPressed: (state) => state.axes === "local" }),
    ),
    toolGroup(
      "Selection",
      toolIcon("select-all", "Select all faces", "select-all", () => run("select all"), { isEnabled: hasPart }),
      toolIcon("select-none", "Select none", "select-none", () => run("select none"), { isEnabled: hasPart }),
      toolIcon("select-grow", "Grow selection", "select-grow", () => run("select grow"), { isEnabled: hasFaces }),
      toolIcon("select-invert", "Invert selection", "select-invert", () => run("select invert"), { isEnabled: hasPart }),
    ),
    toolGroup(
      "Whole part",
      toolIcon("subdivide", "Subdivide", "mesh-subdivide", () => run("mesh subdivide"), { isEnabled: hasPart }),
      toolIcon("relax", "Relax", "mesh-relax", () => run("mesh relax"), { isEnabled: hasPart }),
      toolIcon("mirror", "Mirror", "mesh-mirror", () => run("mesh mirror"), { isEnabled: hasPart }),
      toolIcon("repeat", "Repeat around", "", repeat, { isEnabled: hasPart }),
    ),
    toolGroup("Combine", combine("Join", "join"), combine("Cut", "cut"), combine("Overlap", "overlap")),
    toolGroup("Add part", ...SHAPES.map((shape) => toolIcon(shape, withCapital(shape), "", () => run(`part add ${shape}`)))),
  );

  fillFaceTools(faceTools, facesGroup, actions);

  right.append(
    activePartSection(run),
    group(
      "section",
      group(
        "dials",
        settingDial(actions, "copyCount", "Copies", 2, 72, 1),
        settingDial(actions, "combineDetail", "Detail", 64, 256, 8),
        ...gridDials(run),
      ),
      labelledRow("Combine with", partChoice("Combine with", "otherPartId", "Choose a part")),
      labelledRow("Repeat around", partChoice("Repeat around", "repeatCenterId", "Scene middle")),
      gridUnitRow(run),
    ),
    sideViewsSection(actions),
    historySection(),
  );

  // A drop-down list of every part except the active one.
  function partChoice(label, settingName, emptyLabel) {
    let state = null;
    // A deleted part shows as nothing chosen.
    const findChosen = () => findOtherPart(state, settings[settingName]);

    function readRows() {
      const chosenIndex = findChosen();
      const nothing = {
        label: emptyLabel,
        isChosen: chosenIndex < 0,
        action: () => changeSetting(settingName, null),
      };
      const rows = [nothing, "line"];
      for (let index = 0; index < state.parts.length; index += 1) {
        const part = state.parts[index];
        if (index !== state.activePart) {
          rows.push({
            label: part.name,
            isChosen: index === chosenIndex,
            action: () => changeSetting(settingName, part.id),
          });
        }
      }
      return rows;
    }

    const button = dropdown(readRows);
    onRefresh((newState) => {
      state = newState;
      const chosenIndex = findChosen();
      showChoice(button, label, chosenIndex < 0 ? emptyLabel : state.parts[chosenIndex].name);
    });
    return button;
  }
}

// The tools for selected faces. They open beside the Faces group while there is
// something selected.
function fillFaceTools(container, facesGroup, actions) {
  const { run } = actions;
  const count = element("span");
  const setting = (name, label, lowest, highest, step, decimals, actionId) => slider({
    label: label,
    lowest: lowest,
    highest: highest,
    step: step,
    format: (value) => value.toFixed(decimals),
    read: () => actions.settings[name],
    change: (value) => actions.changeSetting(name, value),
    readHint: () => shortcutText(actionId),
  });
  container.append(
    sectionWithActions(
      count,
      [
        wordButton("Grow", () => run("select grow")),
        wordButton("Invert", () => run("select invert")),
        wordButton("Delete", () => run("face delete")),
      ],
      setting("extrudeDistance", "Extrude", -0.5, 0.5, 0.01, 2, "face-extrude"),
      setting("insetAmount", "Inset", 0.005, 0.2, 0.005, 3, "face-inset"),
    ),
  );
  onRefresh((state) => {
    const isOne = state.selectedFaceCount === 1;
    count.textContent = `${formatCount(state.selectedFaceCount)} ${isOne ? "face" : "faces"}`;
    container.hidden = !hasFaces(state);
    placeBesideGroup();
  });
  // In a short window the tools on the left can scroll.
  document.getElementById("left-panel").onscroll = placeBesideGroup;

  function placeBesideGroup() {
    const areaTop = container.offsetParent === null ? 0 : container.offsetParent.getBoundingClientRect().top;
    const top = facesGroup.getBoundingClientRect().top - areaTop;
    container.style.top = `${Math.max(0, top)}px`;
  }
}

function settingDial(actions, name, label, lowest, highest, step, format) {
  return dial({
    label: label,
    lowest: lowest,
    highest: highest,
    step: step,
    format: format,
    read: () => actions.settings[name],
    change: (value) => actions.changeSetting(name, value),
  });
}

// ----- Sculpt -----

function buildSculptPanels(left, right, actions) {
  const { run } = actions;
  const brushDial = (name, label, lowest, highest, step, format) => dial({
    label: label,
    lowest: lowest,
    highest: highest,
    step: step,
    format: format,
    read: (state) => state.brush[name],
    change: (value) => run(`brush ${name} ${value}`),
  });

  const brushButtons = BRUSHES.map((name) => {
    const choice = button("", () => run(`brush type ${name}`), {
      className: "brush",
      isPressed: (state) => state.brush.type === name,
      hint: () => withShortcut(withCapital(name), `brush-${name}`),
    });
    choice.setAttribute("aria-label", withCapital(name));
    const picture = document.createElement("img");
    picture.src = `brushes/${name}.webp`;
    picture.alt = "";
    choice.append(picture);
    return choice;
  });
  left.append(
    toolGroup("Brush", ...brushButtons),
    toolGroup("Stroke", toolIcon("mirror", "Mirror on X", "brush-mirror", () => run("brush mirror toggle"), {
      isPressed: (state) => state.brush.isMirrored,
    })),
    toolGroup(
      "Mask",
      toolIcon("invert-mask", "Invert mask", "mask-invert", () => run("mask invert"), { isEnabled: hasPart }),
      toolIcon("clear-mask", "Clear mask", "mask-clear", () => run("mask clear"), { isEnabled: hasPart }),
    ),
  );

  const brushName = element("span");
  onRefresh((state) => {
    brushName.textContent = `${withCapital(state.brush.type)} brush`;
  });
  const direction = segments("Direction", [[false, "Add"], [true, "Carve"]],
    (state) => state.brush.isCarving,
    (value) => run(`brush carve ${value ? 1 : 0}`));
  right.append(
    sectionWithActions(brushName, [direction], group(
      "dials",
      brushDial("size", "Size", 4, 200, 1, (value) => `${Math.round(value)} px`),
      brushDial("strength", "Strength", 0, 1, 0.01, formatPercent),
      brushDial("hardness", "Hardness", 0, 1, 0.01, formatPercent),
      brushDial("smoothing", "Smoothing", 0, 1, 0.01, formatPercent),
    )),
    sectionWithActions("Detail", [wordButton("Subdivide", () => run("mesh subdivide"), {
      isEnabled: hasPart,
      hint: () => "Split every face into four, so brushes can add finer detail",
    })], facts((state) => {
      const part = readActivePart(state);
      return part === undefined ? [] : [["Faces", formatCount(part.faces)], ["Points", formatCount(part.points)]];
    })),
    gridSection(run),
    sideViewsSection(actions),
    historySection(),
  );
}

// ----- Topology -----

function buildTopologyPanels(left, right, actions) {
  const { run, settings } = actions;
  const hasNewCage = (state) => state.newCage !== undefined;

  left.append(toolGroup(
    "New cage",
    toolIcon("build-cage", "Build new cage", "", () => run(`cage build ${settings.targetFaces} ${settings.cageSmoothing}`), { isEnabled: hasPart }),
    toolIcon("replace-cage", "Replace old cage", "", () => run("cage replace"), { isMain: true, isEnabled: hasNewCage }),
    toolIcon("delete", "Discard new cage", "", () => run("cage discard"), { isEnabled: hasNewCage }),
  ));

  const bars = group("bars");
  onRefresh((state) => {
    bars.replaceChildren();
    const cage = state.newCage || state.cage;
    if (cage === undefined) {
      return;
    }
    const tallest = Math.max(...cage.qualityBars, 1);
    for (const count of cage.qualityBars) {
      const bar = element("div");
      bar.style.height = `${(count / tallest) * 100}%`;
      bars.append(bar);
    }
  });

  right.append(
    section(
      "New cage",
      element("p", "note", "Rebuilds the active part with even, four-sided faces. The old cage stays until you replace it."),
      group(
        "dials",
        settingDial(actions, "targetFaces", "Target faces", 500, 60000, 100, formatCount),
        settingDial(actions, "cageSmoothing", "Smoothing", 0, 30, 1),
      ),
      labelledRow("Compare", segments("Compare", [["old", "Old cage"], ["split", "Split"], ["new", "New cage"]],
        (state) => state.compare,
        (value) => run(`cage compare ${value}`))),
      labelledRow("Color by", segments("Color by", [["material", "Plain"], ["density", "Density"], ["quality", "Quality"]],
        (state) => state.colorBy,
        (value) => run(`color ${value}`))),
    ),
    section("Face quality", bars, facts((state) => {
      const rows = [];
      const cage = state.newCage || state.cage;
      if (cage !== undefined) {
        rows.push(["Average", `${cage.averageQuality.toFixed(2)} of 1`]);
      }
      if (state.newCage !== undefined) {
        rows.push(["New cage", formatCount(state.newCage.faces)]);
        rows.push(["Four-sided", formatPercent(state.newCage.fourSided / state.newCage.faces)]);
      }
      if (state.cage !== undefined) {
        rows.push(["Old cage", formatCount(state.cage.faces)]);
        rows.push(["Old four-sided", formatPercent(state.cage.fourSided / Math.max(state.cage.faces, 1))]);
      }
      return rows;
    })),
    gridSection(run),
    sideViewsSection(actions),
    historySection(),
  );
}

// ----- UV Layout -----

function buildUvPanels(left, right, actions) {
  const { run, settings } = actions;
  const hasLayout = (state) => state.uv !== undefined;
  const hasIsland = (state) => hasLayout(state) && state.uv.selectedIsland >= 0;

  left.append(
    toolGroup("Unwrap", toolIcon("unwrap", "Unwrap", "", () => run(`uv unwrap ${settings.angleLimit} ${settings.islandGap}`), {
      isMain: true,
      isEnabled: hasPart,
    })),
    toolGroup(
      "Island",
      toolIcon("turn-left", "Turn left", "", () => run("uv rotate 15"), { isEnabled: hasIsland }),
      toolIcon("turn-right", "Turn right", "", () => run("uv rotate -15"), { isEnabled: hasIsland }),
      toolIcon("bigger", "Bigger", "", () => run("uv scale 1.1"), { isEnabled: hasIsland }),
      toolIcon("smaller", "Smaller", "", () => run("uv scale 0.9"), { isEnabled: hasIsland }),
    ),
    toolGroup("Layout", toolIcon("show-all", "Show the whole layout", "", () => run("uv frame"))),
  );

  const islandRows = element("div", "island-rows");
  onRefresh((state) => {
    islandRows.replaceChildren();
    if (!hasLayout(state)) {
      islandRows.append(element("p", "note", "Not unwrapped yet."));
      return;
    }
    // Very long lists would be slow to show and hard to use.
    const MOST_ROWS = 40;
    for (let index = 0; index < Math.min(state.uv.islands.length, MOST_ROWS); index += 1) {
      const island = state.uv.islands[index];
      const row = element("div", index === state.uv.selectedIsland ? "row is-active" : "row");
      const swatch = element("span", "swatch");
      const [red, green, blue] = island.color.map((channel) => Math.round(channel * 255));
      swatch.style.background = `rgb(${red}, ${green}, ${blue})`;
      const name = element("button", "row-name", `Island ${index + 1}`);
      name.addEventListener("click", () => run(`uv select ${index}`));
      row.append(swatch, name, element("span", "row-count", formatCount(island.faces)));
      islandRows.append(row);
    }
  });

  right.append(
    section(
      "Unwrap",
      element("p", "note", "Cuts the active part into islands and lays them flat in the square."),
      group(
        "dials",
        settingDial(actions, "angleLimit", "Angle limit", 20, 85, 1, (value) => `${value}°`),
        settingDial(actions, "islandGap", "Gap", 0, 0.03, 0.001, (value) => `${(value * 100).toFixed(1)}%`),
      ),
      labelledRow("Color by", segments("Color by", [["material", "Plain"], ["islands", "Island"], ["stretch", "Stretch"]],
        (state) => state.colorBy,
        (value) => run(`color ${value}`))),
    ),
    section("Islands", islandRows, facts((state) => {
      if (!hasLayout(state)) {
        return [];
      }
      return [
        ["Square used", formatPercent(state.uv.usedShare)],
        ["Average stretch, 1 is none", state.uv.averageStretch.toFixed(2)],
        ["Seam edges", formatCount(state.uv.seamEdges)],
      ];
    })),
    section("Display", group(
      "stack",
      check("Checker on the model", () => settings.showsChecker, (value) => actions.changeSetting("showsChecker", value)),
      check("Checker on the layout", () => settings.showsUvChecker, (value) => actions.changeSetting("showsUvChecker", value)),
      check("Seams in red", () => settings.showsSeams, (value) => actions.changeSetting("showsSeams", value)),
    )),
    historySection(),
  );
}

// ----- Sections shared by several workspaces -----

function activePartSection(run) {
  const name = element("span");
  onRefresh((state) => {
    const part = readActivePart(state);
    name.textContent = part === undefined ? "No part" : part.name;
  });
  const row = (label, place) => numberRow(
    label,
    (state) => {
      const part = readActivePart(state);
      return part === undefined ? undefined : part[place];
    },
    (drag) => drag[place],
    (numbers) => run(`place ${place} ${numbers.join(" ")}`),
  );
  const axisNames = group("field-row", element("span"));
  for (const axis of ["x", "y", "z"]) {
    axisNames.append(element("b", `axis-${axis}`, axis.toUpperCase()));
  }
  const size = group("field-row", element("span", "", "Size, m"));
  const sizeValues = [element("output"), element("output"), element("output")];
  size.append(...sizeValues);
  onRefresh((state) => {
    for (let axis = 0; axis < sizeValues.length; axis += 1) {
      const hasSize = state.activeDetails !== undefined;
      sizeValues[axis].textContent = hasSize ? state.activeDetails.size[axis].toFixed(3) : "";
    }
  });
  return sectionWithActions(
    name,
    [
      wordButton("Duplicate", () => run("part duplicate"), { isEnabled: hasPart }),
      wordButton("Delete", () => run("part delete"), { isEnabled: hasPart }),
    ],
    axisNames,
    row("Position", "position"),
    row("Rotation", "rotation"),
    row("Scale", "scale"),
    size,
  );
}

// The floor grid: how far it reaches, and how far apart its lines are.
function gridSection(run) {
  return section("Grid", group("dials", ...gridDials(run)), gridUnitRow(run));
}

export function gridDials(run) {
  const nearestSpacing = (state) => {
    let nearest = 0;
    for (let index = 0; index < GRID_SPACINGS.length; index += 1) {
      const distance = Math.abs(GRID_SPACINGS[index] - state.grid.spacing);
      if (distance < Math.abs(GRID_SPACINGS[nearest] - state.grid.spacing)) {
        nearest = index;
      }
    }
    return nearest;
  };
  return [
    dial({
      label: "Grid lines",
      lowest: 1,
      highest: MOST_GRID_LINES_EACH_SIDE,
      step: 1,
      read: (state) => state.grid.linesEachSide,
      change: (value) => run(`grid size ${value}`),
      // An infinite grid has no size.
      isEnabled: (state) => !state.grid.isInfinite,
    }),
    dial({
      label: "Grid spacing",
      lowest: 0,
      highest: GRID_SPACINGS.length - 1,
      step: 1,
      read: nearestSpacing,
      change: (index) => run(`grid spacing ${GRID_SPACINGS[index]}`),
      format: (index, state) => `${Number(state.grid.spacing.toPrecision(6))} ${state.grid.unit}`,
      readTyped: (state) => Number(state.grid.spacing.toPrecision(6)),
      changeTyped: (spacing) => run(`grid spacing ${spacing}`),
    }),
  ];
}

function gridUnitRow(run) {
  const units = GRID_UNITS.map((unit) => [unit, unit]);
  const choice = segments("Grid unit", units, (state) => state.grid.unit, (unit) => run(`grid unit ${unit}`));
  choice.classList.add("is-plain");
  return labelledRow("Grid unit", choice);
}

// The model from the front, the right and the top. Clicking one turns the main
// view the same way. app.js draws the pictures.
function sideViewsSection(actions) {
  const views = group("side-views");
  for (const [view, label] of SIDE_VIEWS) {
    const choice = element("button");
    choice.type = "button";
    choice.title = `Look from the ${label.toLowerCase()}`;
    choice.addEventListener("click", () => actions.run(`view ${label.toLowerCase()}`));
    const canvas = document.createElement("canvas");
    canvas.dataset.view = view;
    choice.append(canvas, element("span", "", label));
    views.append(choice);
  }
  const toggle = wordButton("", actions.toggleSideViews, { hint: () => withShortcut("Show or hide side views", "side-views") });
  onRefresh(() => {
    views.hidden = !actions.settings.showsSideViews;
    toggle.textContent = actions.settings.showsSideViews ? "Hide" : "Show";
  });
  return sectionWithActions("Side views", [toggle], views);
}

// One line with the last change. Clicking it lists the changes before it.
function historySection() {
  const summary = element("span", "muted");
  const rows = element("ol", "history-rows");
  const heading = element("button", "history-head");
  heading.type = "button";
  const arrow = icon("arrow-right");
  heading.append(element("h3", "", "History"), summary, arrow);
  let isOpen = false;
  function showOrHideRows() {
    rows.hidden = !isOpen;
    heading.setAttribute("aria-expanded", String(isOpen));
    heading.title = isOpen ? "Hide earlier changes" : "Show earlier changes";
  }
  heading.addEventListener("click", () => {
    isOpen = !isOpen;
    showOrHideRows();
  });
  showOrHideRows();
  onRefresh((state) => {
    const steps = state.stepCount === 1 ? "1 step" : `${state.stepCount} steps`;
    summary.textContent = state.stepCount === 0 ? "Nothing changed yet" : `${state.history[0]}, ${steps}`;
    rows.replaceChildren(...state.history.map((name) => element("li", "", name)));
  });
  return group("section", heading, rows);
}
