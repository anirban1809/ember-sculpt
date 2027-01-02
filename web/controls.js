// Builds the buttons, sliders and other controls used in the panels.
//
// Controls that show part of the app's state add a function to `refreshers`.
// Those functions run after every change, so a control always shows the truth.
// During a gizmo drag only the functions in `dragRefreshers` run, because
// updating every control for each picture would make the drag lag.

let refreshers = [];
let dragRefreshers = [];

export function clearControls(...containers) {
  refreshers = [];
  dragRefreshers = [];
  for (const container of containers) {
    container.replaceChildren();
  }
}

export function refreshControls(state) {
  for (const refresh of refreshers) {
    refresh(state);
  }
}

export function refreshDraggedControls(drag) {
  for (const refresh of dragRefreshers) {
    refresh(drag);
  }
}

export function onRefresh(refresh) {
  refreshers.push(refresh);
}

// Builds controls that don't belong to the panels, such as those of a window.
// Returns a function that refreshes them. It is given the state.
export function buildApart(build) {
  const panelRefreshers = refreshers;
  refreshers = [];
  build();
  const ownRefreshers = refreshers;
  refreshers = panelRefreshers;
  return (state) => {
    for (const refresh of ownRefreshers) {
      refresh(state);
    }
  };
}

export function element(tag, className, text) {
  const result = document.createElement(tag);
  if (className) {
    result.className = className;
  }
  if (text !== undefined) {
    result.textContent = text;
  }
  return result;
}

export function section(title, ...contents) {
  return sectionWithActions(title, [], ...contents);
}

// A section with a few buttons beside its title. `title` is text, or an element
// when it changes.
export function sectionWithActions(title, actions, ...contents) {
  const heading = element("h3");
  heading.append(title);
  const result = element("section", "section");
  result.append(group("section-head", heading, ...actions), ...contents);
  return result;
}

// A button that is only a word, for actions that shouldn't draw attention.
export function wordButton(label, onClick, options = {}) {
  return button(label, onClick, { ...options, className: "word-button" });
}

// A picture from the icons folder. It takes the colour of the text around it.
export function icon(name) {
  const picture = element("span", "icon");
  picture.style.maskImage = `url("icons/${name}.svg")`;
  return picture;
}

export function group(className, ...contents) {
  const result = element("div", className);
  result.append(...contents);
  return result;
}

// options.isPressed and options.isEnabled are given the state and return true or
// false. options.hint returns the text to show when the pointer rests on it.
export function button(label, onClick, options = {}) {
  const result = element("button", options.className || "button", label);
  result.type = "button";
  if (options.hint) {
    // Read again after every change, because it may name a shortcut.
    onRefresh(() => {
      result.title = options.hint();
    });
  }
  result.addEventListener("click", onClick);
  if (options.isPressed) {
    onRefresh((state) => result.setAttribute("aria-pressed", String(options.isPressed(state))));
  }
  if (options.isEnabled) {
    onRefresh((state) => {
      result.disabled = !options.isEnabled(state);
    });
  }
  return result;
}

// A button that shows a picture from the icons folder instead of words.
// The label is read aloud by screen readers. options.hint should name the
// button too, because nobody can see the label. options.isMain marks the most
// important button of a section. The other options are the same as for button().
export function iconButton(iconName, label, onClick, options) {
  const className = options.isMain ? "icon-button is-main" : "icon-button";
  const result = button("", onClick, { ...options, className: className });
  result.setAttribute("aria-label", label);
  result.append(icon(iconName));
  return result;
}

// A row of buttons where one is chosen. Choices are [value, label] pairs.
export function segments(label, choices, readValue, onChoose) {
  const result = element("div", "segments");
  result.setAttribute("role", "group");
  result.setAttribute("aria-label", label);
  for (const [value, text] of choices) {
    result.append(button(text, () => onChoose(value), {
      className: "segment",
      isPressed: (state) => readValue(state) === value,
    }));
  }
  return result;
}

// options: label, lowest, highest, step, read(state), change(value),
// format(value), and readHint() for a shortcut to show after the value.
export function slider(options) {
  const result = element("label", "slider");
  const value = element("span", "slider-value");
  const hint = element("span", "slider-hint");
  const input = document.createElement("input");
  input.type = "range";
  input.min = options.lowest;
  input.max = options.highest;
  input.step = options.step;
  input.setAttribute("aria-label", options.label);
  result.append(element("span", "slider-name", options.label), input, value);
  if (options.readHint !== undefined) {
    result.append(hint);
  }

  function show(number) {
    const share = (number - options.lowest) / (options.highest - options.lowest);
    // The style sheet colours the track up to here.
    input.style.setProperty("--filled", `${Math.max(0, Math.min(1, share)) * 100}%`);
    value.textContent = options.format ? options.format(number) : String(number);
  }
  input.addEventListener("input", () => {
    const number = Number(input.value);
    show(number);
    options.change(number);
  });
  onRefresh((state) => {
    const number = options.read(state);
    input.value = number;
    show(number);
    if (options.readHint !== undefined) {
      hint.textContent = options.readHint();
    }
  });
  return result;
}

export function check(label, read, change) {
  const result = element("label", "check");
  const input = document.createElement("input");
  input.type = "checkbox";
  input.addEventListener("change", () => change(input.checked));
  onRefresh((state) => {
    input.checked = read(state);
  });
  result.append(input, label);
  return result;
}

// A row of round buttons where one is chosen. `choices` is a list of
// [value, text] pairs. `name` must differ from that of every other row on the
// page, because buttons with the same name turn each other off.
export function radioButtons(name, label, choices, readValue, onChoose) {
  const row = element("div", "radio-buttons");
  row.setAttribute("role", "radiogroup");
  row.setAttribute("aria-label", label);
  for (const [value, text] of choices) {
    const choice = element("label", "check");
    const input = document.createElement("input");
    input.type = "radio";
    input.name = name;
    input.addEventListener("change", () => onChoose(value));
    onRefresh((state) => {
      input.checked = readValue(state) === value;
    });
    choice.append(input, text);
    row.append(choice);
  }
  return row;
}

// Three number boxes for X, Y and Z.
// `read` is given the state, and `readDrag` the gizmo drag in progress.
export function numberRow(label, read, readDrag, change) {
  const result = element("div", "field-row");
  result.append(element("span", "", label));
  const inputs = [];
  let lastNumbers = [0, 0, 0];
  for (const axis of ["X", "Y", "Z"]) {
    const input = document.createElement("input");
    input.inputMode = "decimal";
    input.setAttribute("aria-label", `${label} ${axis}`);
    input.addEventListener("change", () => {
      const numbers = inputs.map((box) => Number(box.value));
      if (numbers.every(Number.isFinite)) {
        change(numbers);
      } else {
        // Not a number, so put the last good value back.
        input.value = lastNumbers[inputs.indexOf(input)].toFixed(3);
      }
    });
    inputs.push(input);
    result.append(input);
  }
  function show(numbers) {
    if (numbers !== undefined) {
      lastNumbers = numbers;
    }
    for (let index = 0; index < inputs.length; index += 1) {
      // Don't overwrite what someone is still typing.
      if (document.activeElement !== inputs[index]) {
        inputs[index].value = numbers === undefined ? "" : numbers[index].toFixed(3);
      }
      inputs[index].disabled = numbers === undefined;
    }
  }
  onRefresh((state) => show(read(state)));
  dragRefreshers.push((drag) => show(readDrag(drag)));
  return result;
}

// A round dial with its value and its name below. Drag it up or right for more,
// or down or left for less. The value can also be clicked and typed.
//
// options: label, lowest, highest, step, read(state), change(number). Also, if
// needed: format(number, state) writes the value, readTyped(state) and
// changeTyped(number) are used for typing when the dial's own numbers aren't the
// real ones, and isEnabled(state).
export function dial(options) {
  const DRAG_FOR_FULL_TURN = 160;
  const result = element("div", "dial");
  const face = makeDialFace();
  face.picture.setAttribute("role", "slider");
  face.picture.setAttribute("tabindex", "0");
  face.picture.setAttribute("aria-label", options.label);
  face.picture.setAttribute("aria-valuemin", options.lowest);
  face.picture.setAttribute("aria-valuemax", options.highest);
  const input = document.createElement("input");
  input.inputMode = "decimal";
  input.setAttribute("aria-label", `${options.label}, type a number`);
  result.append(face.picture, input, element("span", "", options.label));

  const range = options.highest - options.lowest;
  let current = options.lowest;
  let lastState = null;
  let drag = null;
  let isUsable = true;

  function write(number) {
    return options.format === undefined ? String(number) : options.format(number, lastState);
  }

  function show(number) {
    current = number;
    const share = Math.max(0, Math.min(1, (number - options.lowest) / range));
    face.show(share);
    face.picture.setAttribute("aria-valuenow", String(number));
    face.picture.setAttribute("aria-valuetext", write(number));
    // Don't overwrite what someone is still typing.
    if (document.activeElement !== input) {
      input.value = write(number);
    }
  }

  function changeTo(number) {
    const stepped = options.lowest + Math.round((number - options.lowest) / options.step) * options.step;
    const limited = Math.max(options.lowest, Math.min(options.highest, stepped));
    // Adding many small steps leaves tiny errors, such as 0.30000000000000004.
    const tidy = Number(limited.toFixed(4));
    if (isUsable && tidy !== current) {
      show(tidy);
      options.change(tidy);
    }
  }

  face.picture.addEventListener("pointerdown", (event) => {
    face.picture.setPointerCapture(event.pointerId);
    drag = { x: event.clientX, y: event.clientY, start: current };
  });
  face.picture.addEventListener("pointermove", (event) => {
    if (drag !== null) {
      const distance = event.clientX - drag.x + drag.y - event.clientY;
      changeTo(drag.start + (distance / DRAG_FOR_FULL_TURN) * range);
    }
  });
  for (const ending of ["pointerup", "pointercancel"]) {
    face.picture.addEventListener(ending, () => {
      drag = null;
    });
  }
  face.picture.addEventListener("keydown", (event) => {
    if (event.key === "ArrowUp" || event.key === "ArrowRight") {
      event.preventDefault();
      changeTo(current + options.step);
    } else if (event.key === "ArrowDown" || event.key === "ArrowLeft") {
      event.preventDefault();
      changeTo(current - options.step);
    }
  });

  input.addEventListener("focus", () => {
    // Only the number, without its unit, so it is ready to be replaced.
    input.value = String(options.readTyped === undefined ? current : options.readTyped(lastState));
    input.select();
  });
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      input.blur();
    }
  });
  input.addEventListener("change", () => {
    const number = Number(input.value);
    if (input.value.trim() === "" || !Number.isFinite(number)) {
      return;
    }
    if (options.changeTyped === undefined) {
      changeTo(number);
    } else {
      options.changeTyped(number);
    }
  });
  // Shows what was kept, which is the last good value if this one was refused.
  input.addEventListener("blur", () => {
    input.value = write(current);
  });

  onRefresh((state) => {
    lastState = state;
    isUsable = options.isEnabled === undefined || options.isEnabled(state);
    result.classList.toggle("is-disabled", !isUsable);
    input.disabled = !isUsable;
    show(options.read(state));
  });
  return result;
}

// The drawing of a dial: a track with a gap at the bottom, and a pointer.
function makeDialFace() {
  const WIDTH = 48;
  const HEIGHT = 42;
  const CENTER_X = 24;
  const CENTER_Y = 23;
  const TRACK_RADIUS = 19;
  const KNOB_RADIUS = 13.5;
  const START_DEGREES = -225;
  const TURN_DEGREES = 270;

  function placeAt(degrees, radius) {
    const radians = (degrees * Math.PI) / 180;
    return [CENTER_X + radius * Math.cos(radians), CENTER_Y + radius * Math.sin(radians)];
  }
  function writeArc(endDegrees) {
    const isLong = endDegrees - START_DEGREES > 180;
    const from = placeAt(START_DEGREES, TRACK_RADIUS).join(" ");
    const to = placeAt(endDegrees, TRACK_RADIUS).join(" ");
    return `M${from} A${TRACK_RADIUS} ${TRACK_RADIUS} 0 ${isLong ? 1 : 0} 1 ${to}`;
  }

  const picture = makeSvgElement("svg", { width: WIDTH, height: HEIGHT, viewBox: `0 0 ${WIDTH} ${HEIGHT}` });
  const track = makeSvgElement("path", { class: "dial-track", d: writeArc(START_DEGREES + TURN_DEGREES) });
  const filled = makeSvgElement("path", { class: "dial-filled" });
  const knob = makeSvgElement("circle", { class: "dial-knob", cx: CENTER_X, cy: CENTER_Y, r: KNOB_RADIUS });
  const pointer = makeSvgElement("line", { class: "dial-pointer" });
  picture.append(track, filled, knob, pointer);

  // `share` is how far the dial is turned, from 0 to 1.
  function show(share) {
    const degrees = START_DEGREES + TURN_DEGREES * share;
    const [fromX, fromY] = placeAt(degrees, 7);
    const [toX, toY] = placeAt(degrees, 12);
    filled.setAttribute("d", writeArc(degrees));
    pointer.setAttribute("x1", fromX);
    pointer.setAttribute("y1", fromY);
    pointer.setAttribute("x2", toX);
    pointer.setAttribute("y2", toY);
  }
  return { picture, show };
}

function makeSvgElement(kind, values) {
  const result = document.createElementNS("http://www.w3.org/2000/svg", kind);
  for (const [name, value] of Object.entries(values)) {
    result.setAttribute(name, value);
  }
  return result;
}

// A name on the left and a control on the right.
export function labelledRow(label, control) {
  return group("labelled-row", element("span", "", label), control);
}

// A list of label and value pairs, read fresh from the state each time.
export function facts(readRows) {
  const result = element("dl", "facts");
  onRefresh((state) => {
    result.replaceChildren();
    for (const [label, value] of readRows(state)) {
      result.append(element("dt", "", label), element("dd", "", value));
    }
  });
  return result;
}

export function formatPercent(share) {
  return `${Math.round(share * 100)}%`;
}

export function formatCount(count) {
  return count.toLocaleString("en-US");
}
