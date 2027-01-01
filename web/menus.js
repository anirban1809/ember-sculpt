// The menu bar. Each menu is a list of rows:
//   { label, shortcut, action }   something to click
//   { label, rows }               a menu inside the menu
//   "line"                        a dividing line
// A row with no action or rows is shown greyed out. One with `isChosen` has a tick.
// The Mac app has the same menus, in mac/Sources/EmberModel/Menus.swift.

import { element, icon } from "./controls.js";

// The open menu: its list, the button that opened it, and what had the focus before.
let openMenu = null;
// The title whose menu was asked for last.
let wantedTitle = null;

const GAP_TO_EDGE = 6;
const GAP_TO_BUTTON = 3;

export function closeMenus() {
  if (openMenu === null) {
    return;
  }
  const { list, title, focusedBefore } = openMenu;
  const hadFocus = list.contains(document.activeElement);
  openMenu = null;
  list.remove();
  if (title !== null) {
    title.setAttribute("aria-expanded", "false");
  }
  if (hadFocus && focusedBefore !== null) {
    focusedBefore.focus({ preventScroll: true });
  }
}

// `title` is the button that opened the menu, or null after a right click.
function rememberOpenMenu(list, title) {
  openMenu = { list: list, title: title, focusedBefore: document.activeElement };
  if (title !== null) {
    title.setAttribute("aria-expanded", "true");
    openMenu.focusedBefore = title;
  }
}

// `readRows` is called each time a menu opens, so its rows are always current.
// A menu with an `icon` shows that picture instead of its label.
export function buildMenuBar(container, menus) {
  container.classList.add("menu-bar");
  for (const { label, icon: iconName, readRows } of menus) {
    const holder = element("div", "menu");
    const title = element("button", "", iconName === undefined ? label : "");
    title.type = "button";
    if (iconName !== undefined) {
      title.setAttribute("aria-label", label);
      title.title = label;
      title.append(icon(iconName));
    }
    title.setAttribute("aria-haspopup", "true");
    title.setAttribute("aria-expanded", "false");

    async function show() {
      wantedTitle = title;
      const rows = await readRows();
      // Another menu may have been opened while the rows were read.
      if (wantedTitle !== title) {
        return;
      }
      closeMenus();
      const list = makeList(rows);
      holder.append(list);
      rememberOpenMenu(list, title);
      list.focus();
    }
    title.addEventListener("click", () => {
      const isOpen = openMenu !== null && openMenu.title === title;
      if (isOpen) {
        closeMenus();
      } else {
        show();
      }
    });
    title.addEventListener("pointerenter", () => {
      const openTitle = openMenu === null ? null : openMenu.title;
      const isAnotherOpen = openTitle !== title && container.contains(openTitle);
      if (isAnotherOpen) {
        show();
      }
    });
    holder.append(title);
    container.append(holder);
  }
}

// Makes the keys work in every menu, and clicks outside a menu close it.
export function connectMenus() {
  document.addEventListener("pointerdown", closeWhenOutside);
  // Scrolling or resizing would move the button away from its menu.
  document.addEventListener("wheel", closeWhenOutside, { passive: true });
  window.addEventListener("resize", closeMenus);
  // Runs before the app's own shortcuts, so that a key only does one thing.
  document.addEventListener("keydown", pressKey, { capture: true });
}

function closeWhenOutside(event) {
  if (openMenu === null) {
    return;
  }
  // The button that opened the menu closes it by itself when it is clicked.
  const isOnTitle = openMenu.title !== null && openMenu.title.contains(event.target);
  if (!openMenu.list.contains(event.target) && !isOnTitle) {
    closeMenus();
  }
}

// Opens a menu at a place on the page, after a right click.
export function showMenuAt(x, y, rows) {
  closeMenus();
  const holder = makeFloatingMenu(rows, document.body);
  const list = holder.firstElementChild;
  // Moved back inside the window if it would stick out.
  const mostLeft = window.innerWidth - list.offsetWidth - GAP_TO_EDGE;
  const ROOM_FOR_INNER_MENU = 200;
  const hasRoomRight = x + list.offsetWidth + ROOM_FOR_INNER_MENU < window.innerWidth;
  holder.classList.toggle("opens-left", !hasRoomRight);
  const mostTop = window.innerHeight - list.offsetHeight - GAP_TO_EDGE;
  holder.style.left = `${Math.min(x, mostLeft)}px`;
  holder.style.top = `${Math.min(y, mostTop)}px`;
  rememberOpenMenu(holder, null);
  list.focus();
}

// Opens a list of choices under a button, or closes it if it is open. The rows
// can't have menus inside them, because a long list scrolls.
export function toggleMenuBelow(button, rows) {
  const isOpen = openMenu !== null && openMenu.title === button;
  closeMenus();
  if (isOpen) {
    return;
  }
  // The page behind an open window can't be clicked, so the menu must be in the window.
  const holder = makeFloatingMenu(rows, button.closest("dialog") || document.body);
  const list = holder.firstElementChild;
  const box = button.getBoundingClientRect();
  list.style.minWidth = `${Math.max(box.width, list.offsetWidth)}px`;

  const roomBelow = window.innerHeight - box.bottom - GAP_TO_BUTTON - GAP_TO_EDGE;
  const roomAbove = box.top - GAP_TO_BUTTON - GAP_TO_EDGE;
  const goesAbove = list.offsetHeight > roomBelow && roomAbove > roomBelow;
  list.style.maxHeight = `${goesAbove ? roomAbove : roomBelow}px`;
  list.classList.add("scrolls");

  let top = box.bottom + GAP_TO_BUTTON;
  if (goesAbove) {
    top = box.top - GAP_TO_BUTTON - list.offsetHeight;
  }
  const mostLeft = window.innerWidth - list.offsetWidth - GAP_TO_EDGE;
  holder.style.left = `${Math.min(box.left, mostLeft)}px`;
  holder.style.top = `${top}px`;

  rememberOpenMenu(holder, button);
  const chosen = list.querySelector("[aria-checked=true]");
  if (chosen !== null) {
    chosen.focus();
  } else {
    list.focus();
  }
}

function makeFloatingMenu(rows, parent) {
  const holder = element("div", "menu is-floating");
  holder.append(makeList(rows));
  parent.append(holder);
  return holder;
}

// A button that shows what is chosen now, and opens a list of choices.
// `readRows` is called each time it opens.
export function dropdown(readRows) {
  const button = element("button", "dropdown");
  button.type = "button";
  button.setAttribute("aria-haspopup", "menu");
  button.setAttribute("aria-expanded", "false");
  button.append(element("span"), icon("select-arrow"));
  button.addEventListener("click", () => toggleMenuBelow(button, readRows()));
  return button;
}

export function showChoice(dropdownButton, label, choice) {
  dropdownButton.querySelector("span").textContent = choice;
  dropdownButton.setAttribute("aria-label", `${label}: ${choice}`);
  dropdownButton.title = `${label}: ${choice}`;
}

// ----- Keys -----

function pressKey(event) {
  if (openMenu === null) {
    return;
  }
  // A shortcut such as Ctrl + S still works.
  if (event.metaKey || event.ctrlKey) {
    closeMenus();
    return;
  }
  event.stopPropagation();
  // The browser presses the focused row for these two.
  if (event.key === "Enter" || event.key === " ") {
    return;
  }
  event.preventDefault();

  const current = openMenu.list.contains(document.activeElement) ? document.activeElement : null;
  if (event.key === "Escape" || event.key === "Tab") {
    closeMenus();
  } else if (event.key === "ArrowDown") {
    moveFocus(current, 1);
  } else if (event.key === "ArrowUp") {
    moveFocus(current, -1);
  } else if (event.key === "ArrowRight") {
    goRight(current);
  } else if (event.key === "ArrowLeft") {
    goLeft(current);
  } else {
    focusRowStartingWith(current, event.key);
  }
}

// The list that the arrow keys move in. Before a row has the focus, that is the
// outermost one.
function findList(current) {
  if (current !== null) {
    return current.closest(".menu-list");
  }
  const isList = openMenu.list.classList.contains("menu-list");
  return isList ? openMenu.list : openMenu.list.querySelector(".menu-list");
}

function readChoices(list) {
  return Array.from(list.querySelectorAll(":scope > .menu-row > button:enabled"));
}

function moveFocus(current, step) {
  const choices = readChoices(findList(current));
  if (choices.length === 0) {
    return;
  }
  let index = choices.indexOf(current);
  if (index === -1 && step === -1) {
    index = 0;
  }
  const next = (index + step + choices.length) % choices.length;
  choices[next].focus();
}

// Goes into the menu inside the row, or else to the next menu of the bar.
function goRight(current) {
  const innerList = current === null ? null : current.parentElement.querySelector(".menu-list");
  if (innerList !== null) {
    moveFocus(innerList, 1);
  } else {
    openNextMenu(1);
  }
}

// Goes back to the row that this menu is inside of, or else to the menu before.
function goLeft(current) {
  const outerRow = findList(current).closest(".menu-row");
  if (outerRow !== null) {
    outerRow.querySelector("button").focus();
  } else {
    openNextMenu(-1);
  }
}

function openNextMenu(step) {
  const bar = openMenu.title === null ? null : openMenu.title.closest(".menu-bar");
  if (bar === null) {
    return;
  }
  const titles = Array.from(bar.querySelectorAll(":scope > .menu > button"));
  const next = (titles.indexOf(openMenu.title) + step + titles.length) % titles.length;
  if (titles[next] !== openMenu.title) {
    titles[next].click();
  }
}

// Goes to the next row that starts with the typed letter.
function focusRowStartingWith(current, letter) {
  const choices = readChoices(findList(current));
  const start = choices.indexOf(current);
  for (let step = 1; step <= choices.length; step += 1) {
    const choice = choices[(start + step) % choices.length];
    if (choice.textContent.toLowerCase().startsWith(letter.toLowerCase())) {
      choice.focus();
      return;
    }
  }
}

// ----- Drawing -----

function makeList(rows) {
  const list = element("div", "menu-list");
  list.setAttribute("role", "menu");
  // Can have the focus, but the Tab key doesn't stop at it.
  list.tabIndex = -1;
  for (const row of rows) {
    if (row === "line") {
      list.append(document.createElement("hr"));
      continue;
    }
    const holder = element("div", "menu-row");
    const choice = element("button");
    choice.type = "button";
    choice.setAttribute("role", "menuitem");
    choice.append(element("span", "", row.label));
    holder.append(choice);

    const hasInnerMenu = row.rows !== undefined && row.rows.length > 0;
    if (hasInnerMenu) {
      choice.append(element("span", "shortcut", "\u25b8"));
      choice.setAttribute("aria-haspopup", "true");
      holder.append(makeList(row.rows));
    } else if (row.action !== undefined) {
      choice.append(element("span", "shortcut", row.shortcut || ""));
      if (row.isChosen !== undefined) {
        choice.setAttribute("role", "menuitemradio");
        choice.setAttribute("aria-checked", String(row.isChosen));
      }
      if (row.isChosen) {
        choice.append(element("span", "shortcut", "\u2713"));
      }
      choice.addEventListener("click", () => {
        closeMenus();
        row.action();
      });
    } else {
      choice.disabled = true;
    }
    // The highlighted row is the one with the focus, so that the pointer and the
    // arrow keys never highlight two rows at once.
    holder.addEventListener("pointerenter", () => {
      if (choice.disabled) {
        list.focus({ preventScroll: true });
      } else {
        choice.focus({ preventScroll: true });
      }
    });
    list.append(holder);
  }
  return list;
}
