// The export window: a list to choose the format from, and that format's options.
// The engine decides which options each format has.

import { element } from "./controls.js";
import { dropdown, showChoice } from "./menus.js";

// The values of a switch. They match engine/src/exchange/export_options.rs.
const ON = "yes";
const OFF = "no";

let formats = [];
let chosenFormat = null;
let formatDropdown = null;
let exportModel = null;
// What was changed, by the format's name and then by the control's id. Kept until
// the page closes, so the next export starts with the same choices.
const changedChoices = {};

// `exportFormats` is the list from engine.readFormats(). `onExport` is given the
// format's ending and the choices. It returns why it failed, or empty text.
export function showExportDialog(exportFormats, onExport) {
  formats = exportFormats;
  exportModel = onExport;
  if (chosenFormat === null) {
    chosenFormat = formats[0];
  }
  showChosenFormat();
  drawOptions();
  document.getElementById("export-dialog").showModal();
}

export function connectExportDialog() {
  const dialog = document.getElementById("export-dialog");
  document.getElementById("export-form").addEventListener("submit", (event) => {
    // The window must stay open if the export fails.
    event.preventDefault();
    const problem = exportModel(chosenFormat.endings[0], changedChoices[chosenFormat.name] || {});
    showProblem(problem);
    if (problem === "") {
      dialog.close();
    }
  });
  formatDropdown = dropdown(readFormatRows);
  document.getElementById("export-format").append(formatDropdown);
}

function readFormatRows() {
  return formats.map((format) => ({
    label: describeFormat(format),
    isChosen: format === chosenFormat,
    action: () => {
      chosenFormat = format;
      showChosenFormat();
      drawOptions();
    },
  }));
}

function showChosenFormat() {
  showChoice(formatDropdown, "Format", describeFormat(chosenFormat));
}

// For example "OBJ (.obj)".
function describeFormat(format) {
  return `${format.name} (.${format.endings[0]})`;
}

function showProblem(text) {
  const note = document.getElementById("export-problem");
  note.textContent = text;
  note.hidden = text === "";
}

function readChoice(control) {
  const changed = changedChoices[chosenFormat.name];
  if (changed === undefined || changed[control.id] === undefined) {
    return control.start;
  }
  return changed[control.id];
}

function changeChoice(control, value) {
  if (changedChoices[chosenFormat.name] === undefined) {
    changedChoices[chosenFormat.name] = {};
  }
  changedChoices[chosenFormat.name][control.id] = value;
  showProblem("");
}

function drawOptions() {
  document.getElementById("export-note").textContent = chosenFormat.note;
  showProblem("");
  const options = document.getElementById("export-options");
  options.replaceChildren();
  for (const control of chosenFormat.controls) {
    options.append(makeControl(control));
  }
}

// Every row has its label on the left and its control on the right. A switch has
// its label beside the box instead, so its left side stays empty.
function makeControl(control) {
  const row = element("div", "export-row");
  const label = control.kind === "switch" ? "" : control.label;
  row.append(element("span", "", label));
  if (control.kind === "switch") {
    row.append(makeSwitch(control));
  } else if (control.kind === "number") {
    row.append(makeNumberBox(control));
  } else {
    row.append(makeRadioButtons(control));
  }
  return row;
}

function makeSwitch(control) {
  const label = element("label", "check");
  const input = document.createElement("input");
  input.type = "checkbox";
  input.checked = readChoice(control) === ON;
  input.addEventListener("change", () => changeChoice(control, input.checked ? ON : OFF));
  label.append(input, control.label);
  return label;
}

function makeNumberBox(control) {
  const input = element("input", "export-number");
  input.inputMode = "decimal";
  input.setAttribute("aria-label", control.label);
  input.value = readChoice(control);
  // The engine checks the number, so that both apps allow the same.
  input.addEventListener("input", () => changeChoice(control, input.value.trim()));
  return input;
}

function makeRadioButtons(control) {
  const row = element("div", "radio-buttons");
  row.setAttribute("role", "radiogroup");
  row.setAttribute("aria-label", control.label);
  for (const choice of control.choices) {
    const label = element("label", "check");
    const input = document.createElement("input");
    input.type = "radio";
    // Buttons with the same name turn each other off.
    input.name = `export-${control.id}`;
    input.checked = choice.value === readChoice(control);
    input.addEventListener("change", () => changeChoice(control, choice.value));
    label.append(input, choice.label);
    row.append(label);
  }
  return row;
}
