// Builds the buttons, sliders and other controls used in the panels.
//
// Controls that show part of the app's state add a function to `refreshers`.
// Those functions run after every change, so a control always shows the truth.

let refreshers = [];

export function clearControls(...containers) {
  refreshers = [];
  for (const container of containers) {
    container.replaceChildren();
  }
}

export function refreshControls(state) {
  for (const refresh of refreshers) {
    refresh(state);
  }
}

export function onRefresh(refresh) {
  refreshers.push(refresh);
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
  const result = element("section", "section");
  result.append(element("h3", "", title), ...contents);
  return result;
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

// options: label, lowest, highest, step, read(state), change(value), format(value)
export function slider(options) {
  const result = element("label", "slider");
  const fill = element("div", "fill");
  const words = element("div", "words");
  const value = element("span");
  words.append(element("span", "", options.label), value);
  const input = document.createElement("input");
  input.type = "range";
  input.min = options.lowest;
  input.max = options.highest;
  input.step = options.step;
  input.setAttribute("aria-label", options.label);
  result.append(fill, words, input);

  function show(number) {
    const share = (number - options.lowest) / (options.highest - options.lowest);
    fill.style.width = `${Math.max(0, Math.min(1, share)) * 100}%`;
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

// Three number boxes for X, Y and Z.
export function numberRow(label, read, change) {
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
  onRefresh((state) => {
    const numbers = read(state);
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
  });
  return result;
}

// One number box, with its name before it and its unit after it.
// `read` and `readUnit` are given the state.
export function numberField(label, read, change, readUnit) {
  const result = element("div", "number-field");
  const input = document.createElement("input");
  input.inputMode = "decimal";
  input.setAttribute("aria-label", label);
  const unit = element("span");
  let lastNumber = 0;
  // Six significant digits, without trailing zeros.
  const write = (number) => String(Number(number.toPrecision(6)));
  input.addEventListener("change", () => {
    const number = Number(input.value);
    if (input.value.trim() !== "" && Number.isFinite(number)) {
      change(number);
    }
    // Shows what was kept, which is the last good value if this one was refused.
    input.value = write(lastNumber);
  });
  onRefresh((state) => {
    lastNumber = read(state);
    // Don't overwrite what someone is still typing.
    if (document.activeElement !== input) {
      input.value = write(lastNumber);
    }
    unit.textContent = readUnit(state);
  });
  result.append(element("span", "", label), input, unit);
  return result;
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
