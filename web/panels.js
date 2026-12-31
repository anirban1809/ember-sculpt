// The tools and settings shown for each workspace.

import {
  button, check, clearControls, element, facts, formatCount, formatPercent, group, numberField, numberRow, onRefresh,
  section, segments, slider,
} from "./controls.js";
import { withShortcut } from "./shortcuts.js";

const BRUSHES = [
  "clay", "blob", "inflate", "scales", "move", "nudge", "twist", "pinch", "smooth", "flatten", "crease", "mask",
];

const SHAPES = ["box", "sphere", "cylinder", "cone", "torus", "plane"];

// The units the floor grid can be measured in. The names match engine/src/grid.rs.
const GRID_UNITS = ["mm", "cm", "m", "in", "ft"];
const MOST_GRID_LINES_EACH_SIDE = 100;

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

// `actions` comes from app.js: run(command), settings, and changeSetting(name, value).
export function buildPanels(workspace, actions) {
  const left = document.getElementById("left-panel");
  const right = document.getElementById("right-panel");
  const options = document.getElementById("workspace-options");
  const common = document.getElementById("common-options");
  clearControls(left, right, options, common);

  common.append(
    button("Undo", () => actions.run("undo"), { isEnabled: (state) => state.canUndo }),
    button("Redo", () => actions.run("redo"), { isEnabled: (state) => state.canRedo }),
    button("Export", actions.exportObj, { isEnabled: hasPart }),
  );

  if (workspace === "model") {
    buildModelPanels(left, right, options, actions);
  } else if (workspace === "sculpt") {
    buildSculptPanels(left, right, options, actions);
  } else if (workspace === "topology") {
    buildTopologyPanels(left, right, options, actions);
  } else {
    buildUvPanels(left, right, options, actions);
  }
}

// ----- Model -----

function buildModelPanels(left, right, options, actions) {
  const { run, settings, changeSetting } = actions;

  options.append(
    settingSlider(actions, "extrudeDistance", "Extrude", -0.5, 0.5, 0.01, (value) => value.toFixed(2)),
    settingSlider(actions, "insetAmount", "Inset", 0.005, 0.2, 0.005, (value) => value.toFixed(3)),
    settingSlider(actions, "copyCount", "Copies", 2, 72, 1),
    settingSlider(actions, "combineDetail", "Combine detail", 64, 256, 8),
  );

  const tool = (name) => button(withCapital(name), () => run(`tool ${name}`), {
    isPressed: (state) => state.tool === name,
    hint: () => withShortcut(withCapital(name), `tool-${name}`),
  });
  const faceTool = (label, makeCommand) => button(label, () => run(makeCommand()), { isEnabled: hasFaces });
  const meshTool = (label, command) => button(label, () => run(command), { isEnabled: hasPart });

  left.append(
    section(
      "Select",
      group(
        "stack",
        segments("Select", [["part", "Part"], ["face", "Face"]],
          (state) => (state.isSelectingFaces ? "face" : "part"),
          (value) => run(`select mode ${value}`)),
        group("grid-two",
          meshTool("All", "select all"),
          meshTool("None", "select none"),
          button("Grow", () => run("select grow"), { isEnabled: hasFaces }),
          meshTool("Invert", "select invert")),
      ),
    ),
    section("Transform", group(
      "stack",
      group("grid-two", tool("select"), tool("move"), tool("rotate"), tool("scale")),
      segments("Handle directions", [["global", "Global"], ["local", "Local"]],
        (state) => state.axes,
        (value) => run(`axes ${value}`)),
      element("p", "note", "Hold Control while dragging a handle to move in even steps."),
    )),
    section("Add part", group("grid-two", ...SHAPES.map((shape) => button(withCapital(shape), () => run(`part add ${shape}`))))),
    section("Build faces", group(
      "grid-two",
      faceTool("Extrude", () => `face extrude ${settings.extrudeDistance}`),
      faceTool("Inset", () => `face inset ${settings.insetAmount}`),
      faceTool("Delete", () => "face delete"),
      meshTool("Subdivide", "mesh subdivide"),
      meshTool("Relax", "mesh relax"),
      meshTool("Mirror", "mesh mirror"),
    )),
  );

  const combine = (label, how) => button(label, () => run(`combine ${how} ${settings.otherPart} ${settings.combineDetail}`), {
    isEnabled: (state) => settings.otherPart >= 0 && state.parts.length > 1,
  });
  left.append(
    section("Combine with", group(
      "stack",
      partChoice(settings.otherPart, (value) => changeSetting("otherPart", value), "Choose a part"),
      group("grid-two", combine("Join", "join"), combine("Cut", "cut"), combine("Overlap", "overlap")),
    )),
    section("Repeat around", group(
      "stack",
      partChoice(settings.repeatCenter, (value) => changeSetting("repeatCenter", value), "Scene middle"),
      button("Repeat", () => {
        const center = settings.repeatCenter < 0 ? "scene" : settings.repeatCenter;
        run(`repeat ${settings.copyCount} ${center}`);
      }, { isEnabled: hasPart }),
    )),
  );

  right.append(
    partsSection(actions),
    transformSection(run),
    section("Part", group("grid-two", meshTool("Duplicate", "part duplicate"), meshTool("Delete", "part delete"))),
    displaySection(actions),
    gridSection(actions.run),
    historySection(),
  );

  // A drop-down list of every part except the active one.
  function partChoice(startValue, onChoose, emptyLabel) {
    const select = document.createElement("select");
    select.setAttribute("aria-label", emptyLabel);
    select.addEventListener("change", () => onChoose(Number(select.value)));
    let chosen = startValue;
    onRefresh((state) => {
      chosen = select.options.length > 0 ? Number(select.value) : startValue;
      select.replaceChildren(new Option(emptyLabel, "-1"));
      for (let index = 0; index < state.parts.length; index += 1) {
        if (index !== state.activePart) {
          select.append(new Option(state.parts[index].name, String(index)));
        }
      }
      const stillExists = Array.from(select.options).some((option) => Number(option.value) === chosen);
      if (!stillExists) {
        chosen = -1;
        onChoose(-1);
      }
      select.value = String(chosen);
    });
    return select;
  }
}

function settingSlider(actions, name, label, lowest, highest, step, format) {
  return slider({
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

function buildSculptPanels(left, right, options, actions) {
  const { run } = actions;
  const brushSlider = (name, label, lowest, highest, step, format) => slider({
    label: label,
    lowest: lowest,
    highest: highest,
    step: step,
    format: format,
    read: (state) => state.brush[name],
    change: (value) => run(`brush ${name} ${value}`),
  });

  options.append(
    segments("Direction", [[false, "Add"], [true, "Carve"]],
      (state) => state.brush.isCarving,
      (value) => run(`brush carve ${value ? 1 : 0}`)),
    brushSlider("size", "Size", 4, 200, 1, (value) => `${Math.round(value)} px`),
    brushSlider("strength", "Strength", 0, 1, 0.01, formatPercent),
    brushSlider("hardness", "Hardness", 0, 1, 0.01, formatPercent),
    brushSlider("smoothing", "Smoothing", 0, 1, 0.01, formatPercent),
  );

  const brushGrid = group("brushes");
  for (const name of BRUSHES) {
    const choice = button("", () => run(`brush type ${name}`), {
      className: "brush",
      isPressed: (state) => state.brush.type === name,
      hint: () => withShortcut(withCapital(name), `brush-${name}`),
    });
    const picture = document.createElement("img");
    picture.src = `brushes/${name}.webp`;
    picture.alt = "";
    choice.append(picture, withCapital(name));
    brushGrid.append(choice);
  }

  left.append(
    section("Brushes", brushGrid),
    section("Stroke", check("Mirror on X", (state) => state.brush.isMirrored, (value) => run(`brush mirror ${value ? 1 : 0}`))),
    section("Mask", group(
      "stack",
      element("p", "note", "Paint with the Mask brush to protect an area."),
      group("grid-two",
        button("Invert", () => run("mask invert"), { isEnabled: hasPart }),
        button("Clear", () => run("mask clear"), { isEnabled: hasPart })),
    )),
  );
  right.append(
    partsSection(actions),
    section("Detail", group(
      "stack",
      facts((state) => {
        const part = readActivePart(state);
        return part === undefined ? [] : [["Faces", formatCount(part.faces)], ["Points", formatCount(part.points)]];
      }),
      element("p", "note", "Subdivide splits every face into four, so brushes can add finer detail."),
      button("Subdivide", () => run("mesh subdivide"), { isEnabled: hasPart }),
    )),
    displaySection(actions),
    gridSection(actions.run),
    historySection(),
  );
}

// ----- Topology -----

function buildTopologyPanels(left, right, options, actions) {
  const { run, settings } = actions;
  const hasNewCage = (state) => state.newCage !== undefined;

  options.append(
    element("span", "note", "Compare"),
    segments("Compare", [["old", "Old cage"], ["split", "Split"], ["new", "New cage"]],
      (state) => state.compare,
      (value) => run(`cage compare ${value}`)),
    element("span", "note", "Color by"),
    segments("Color by", [["material", "Plain"], ["density", "Density"], ["quality", "Quality"]],
      (state) => state.colorBy,
      (value) => run(`color ${value}`)),
  );

  left.append(
    section("New cage", group(
      "stack",
      element("p", "note", "Rebuilds the active part with even, four-sided faces. The old cage stays until you replace it."),
      settingSlider(actions, "targetFaces", "Target faces", 500, 60000, 100, formatCount),
      settingSlider(actions, "cageSmoothing", "Smoothing", 0, 30, 1),
      button("Build new cage", () => run(`cage build ${settings.targetFaces} ${settings.cageSmoothing}`), { isEnabled: hasPart }),
      button("Replace cage", () => run("cage replace"), { className: "button is-main", isEnabled: hasNewCage }),
      button("Discard", () => run("cage discard"), { isEnabled: hasNewCage }),
    )),
  );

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
    partsSection(actions),
    section("Face quality", group(
      "stack",
      bars,
      facts((state) => {
        const cage = state.newCage || state.cage;
        return cage === undefined ? [] : [["Average", `${cage.averageQuality.toFixed(2)} of 1`]];
      }),
    )),
    section("Topology", facts((state) => {
      const rows = [];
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
    displaySection(actions),
    gridSection(actions.run),
    historySection(),
  );
}

// ----- UV Layout -----

function buildUvPanels(left, right, options, actions) {
  const { run, settings } = actions;
  const hasLayout = (state) => state.uv !== undefined;
  const hasIsland = (state) => hasLayout(state) && state.uv.selectedIsland >= 0;

  options.append(
    element("span", "note", "Color by"),
    segments("Color by", [["material", "Plain"], ["islands", "Island"], ["stretch", "Stretch"]],
      (state) => state.colorBy,
      (value) => run(`color ${value}`)),
  );

  left.append(
    section("Unwrap", group(
      "stack",
      element("p", "note", "Cuts the active part into islands and lays them flat in the square."),
      settingSlider(actions, "angleLimit", "Angle limit", 20, 85, 1, (value) => `${value}°`),
      settingSlider(actions, "islandGap", "Gap", 0, 0.03, 0.001, (value) => `${(value * 100).toFixed(1)}%`),
      button("Unwrap", () => run(`uv unwrap ${settings.angleLimit} ${settings.islandGap}`), {
        className: "button is-main",
        isEnabled: hasPart,
      }),
    )),
    section("Selected island", group(
      "grid-two",
      button("Turn left", () => run("uv rotate 15"), { isEnabled: hasIsland }),
      button("Turn right", () => run("uv rotate -15"), { isEnabled: hasIsland }),
      button("Bigger", () => run("uv scale 1.1"), { isEnabled: hasIsland }),
      button("Smaller", () => run("uv scale 0.9"), { isEnabled: hasIsland }),
    )),
    section("View", group("grid-two", button("Show all", () => run("uv frame")))),
  );

  const islandRows = element("div");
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
    partsSection(actions),
    section("Islands", islandRows),
    section("Layout", facts((state) => {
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

function partsSection(actions) {
  const { run } = actions;
  const rows = element("div");
  onRefresh((state) => {
    rows.replaceChildren();
    if (state.parts.length === 0) {
      rows.append(element("p", "note", "No parts yet. Add one from the Model tab."));
    }
    for (let index = 0; index < state.parts.length; index += 1) {
      const part = state.parts[index];
      const row = element("div", index === state.activePart ? "row is-active" : "row");
      const name = element("button", "row-name", part.name);
      name.title = "Double-click to rename";
      name.addEventListener("click", () => run(`select part ${index}`));
      name.addEventListener("dblclick", () => {
        const newName = window.prompt("Part name", part.name);
        if (newName !== null && newName.trim() !== "") {
          run(`part rename ${index} ${newName}`);
        }
      });
      const eye = element("button", "eye", part.isVisible ? "Hide" : "Show");
      eye.setAttribute("aria-label", `${eye.textContent} ${part.name}`);
      eye.setAttribute("aria-pressed", String(part.isVisible));
      eye.addEventListener("click", () => run(`part show ${index} ${part.isVisible ? 0 : 1}`));
      row.append(name, element("span", "row-count", formatCount(part.faces)), eye);
      rows.append(row);
    }
  });
  return section("Parts", rows);
}

function transformSection(run) {
  const row = (label, name) => numberRow(
    label,
    (state) => {
      const part = readActivePart(state);
      return part === undefined ? undefined : part[name];
    },
    (numbers) => run(`place ${name} ${numbers.join(" ")}`),
  );
  return section("Transform", row("Position", "position"), row("Rotation", "rotation"), row("Scale", "scale"));
}

function displaySection(actions) {
  const { settings, changeSetting, run } = actions;
  return section("Display", group(
    "stack",
    check("Wires on the active part", () => settings.showsWires, (value) => changeSetting("showsWires", value)),
    group("grid-two",
      button("Show all", () => run("view frame")),
      button("Show active", () => run("view focus"), { isEnabled: hasPart })),
  ));
}

// The floor grid: how far it reaches, and how far apart its lines are.
function gridSection(run) {
  const size = slider({
    label: "Grid size",
    lowest: 1,
    highest: MOST_GRID_LINES_EACH_SIDE,
    step: 1,
    read: (state) => state.grid.linesEachSide,
    change: (value) => run(`grid size ${value}`),
    format: (value) => `${value} each side`,
  });
  // An infinite grid has no size.
  onRefresh((state) => {
    size.hidden = state.grid.isInfinite;
  });
  return section("Grid", group(
    "stack",
    check("Infinite grid", (state) => state.grid.isInfinite, (value) => run(`grid infinite ${value ? 1 : 0}`)),
    size,
    segments("Grid unit", GRID_UNITS.map((unit) => [unit, unit]), (state) => state.grid.unit,
      (unit) => run(`grid unit ${unit}`)),
    numberField("Spacing", (state) => state.grid.spacing, (value) => run(`grid spacing ${value}`),
      (state) => state.grid.unit),
  ));
}

function historySection() {
  const rows = element("div", "stack");
  onRefresh((state) => {
    rows.replaceChildren();
    if (state.history.length === 0) {
      rows.append(element("p", "note", "Nothing changed yet."));
    }
    for (const name of state.history) {
      rows.append(element("span", "", name));
    }
  });
  return section("History", rows);
}
