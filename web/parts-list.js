// The list of parts at the top of the right panel. It can hold thousands of
// parts, because only the rows that can be seen are on the page.

import { element, formatCount, group, icon, iconButton, onRefresh, wordButton } from "./controls.js";
import { askForName } from "./dialogs.js";
import { showMenuAt, toggleMenuBelow } from "./menus.js";
import { withShortcut } from "./shortcuts.js";

// The same height as .part-row in style.css.
const ROW_HEIGHT = 23;
// Rows drawn above and below the visible ones, so quick scrolling shows no gaps.
const SPARE_ROWS = 6;
const SMALLEST_HEIGHT = 150;
const HEIGHT_KEY = "ember-model-parts-height";
const IS_MAC = navigator.platform.startsWith("Mac");

// These are kept here so that changing the workspace doesn't reset them.
let searchText = "";
// "all", "visible" or "hidden".
let shownKind = "all";
let openGroups = new Set();
// Where a range starts when someone clicks another row with Shift held.
let rangeStartId = null;
let lastActiveId = null;

// Call this when another document opens, because it has its own groups.
export function resetPartsList() {
  searchText = "";
  shownKind = "all";
  openGroups = new Set();
  rangeStartId = null;
  lastActiveId = null;
}

// Asks for a name, and puts the picked parts in a new group.
export async function groupPickedParts(run, state) {
  if (state.parts.length === 0) {
    return;
  }
  const knownIds = new Set(state.groups.map((known) => known.id));
  const pickedCount = Math.max(state.selectedParts.length, 1);
  const name = await askForName({
    title: "New group",
    label: "Name",
    start: "Group",
    note: pickedCount === 1 ? "The selected part goes in this group." : `The ${pickedCount} selected parts go in this group.`,
    confirmLabel: "Create",
  });
  if (name === null || !run(`group make ${name}`)) {
    return;
  }
  const newGroup = readLatestState().groups.find((candidate) => !knownIds.has(candidate.id));
  if (newGroup !== undefined) {
    openGroups.add(newGroup.id);
    redraw();
  }
}

// Set while the list is on the page.
let readLatestState = () => null;
let redraw = () => {};

// ----- Deciding which rows there are -----

function isListed(part, isInFoundGroup) {
  if (shownKind === "visible" && !part.isVisible) {
    return false;
  }
  if (shownKind === "hidden" && part.isVisible) {
    return false;
  }
  return isInFoundGroup || includesSearch(part.name);
}

function includesSearch(name) {
  return name.toLowerCase().includes(searchText.toLowerCase());
}

function isNarrowed() {
  return searchText !== "" || shownKind !== "all";
}

// Every row in order. A group is listed where its first part is. Rows are
//   { kind: "part", index, part, isInGroup }
//   { kind: "group", group, members, isOpen }    `members` are places in the list
// `listed` holds the places of all listed parts, also those in closed groups.
function makeRows(state) {
  const membersOfGroup = new Map();
  for (let index = 0; index < state.parts.length; index += 1) {
    const groupId = state.parts[index].group;
    if (groupId === undefined) {
      continue;
    }
    if (!membersOfGroup.has(groupId)) {
      membersOfGroup.set(groupId, []);
    }
    membersOfGroup.get(groupId).push(index);
  }

  const rows = [];
  const listed = [];
  const finishedGroups = new Set();
  for (let index = 0; index < state.parts.length; index += 1) {
    const part = state.parts[index];
    if (part.group === undefined) {
      if (isListed(part, false)) {
        rows.push({ kind: "part", index: index, part: part, isInGroup: false });
        listed.push(index);
      }
      continue;
    }
    if (finishedGroups.has(part.group)) {
      continue;
    }
    finishedGroups.add(part.group);
    addGroupRows(state, membersOfGroup.get(part.group), rows, listed);
  }
  return { rows, listed };
}

function addGroupRows(state, members, rows, listed) {
  const groupId = state.parts[members[0]].group;
  const partGroup = state.groups.find((candidate) => candidate.id === groupId);
  const isGroupFound = searchText !== "" && includesSearch(partGroup.name);
  const listedMembers = members.filter((index) => isListed(state.parts[index], isGroupFound));
  if (listedMembers.length === 0) {
    return;
  }
  // While searching, groups are open so that the matches can be seen.
  const isOpen = isNarrowed() || openGroups.has(groupId);
  rows.push({ kind: "group", group: partGroup, members: members, isOpen: isOpen });
  for (const index of listedMembers) {
    listed.push(index);
    if (isOpen) {
      rows.push({ kind: "part", index: index, part: state.parts[index], isInGroup: true });
    }
  }
}

function countFaces(state, indexes) {
  let total = 0;
  for (const index of indexes) {
    total += state.parts[index].faces;
  }
  return total;
}

// ----- Drawing rows -----

function nameWithMatch(name) {
  const result = element("span", "part-name");
  const start = name.toLowerCase().indexOf(searchText.toLowerCase());
  if (searchText === "" || start < 0) {
    result.textContent = name;
    return result;
  }
  const end = start + searchText.length;
  result.append(name.slice(0, start), element("mark", "", name.slice(start, end)), name.slice(end));
  return result;
}

function makeEye(isVisible, name) {
  const eye = element("button", "eye");
  eye.type = "button";
  eye.tabIndex = -1;
  eye.append(icon(isVisible ? "eye" : "eye-closed"));
  const label = `${isVisible ? "Hide" : "Show"} ${name}`;
  eye.setAttribute("aria-label", label);
  eye.title = label;
  return eye;
}

function makePartRow(state, row) {
  const isPicked = state.selectedParts.includes(row.index);
  const isOneOfSeveral = isPicked && state.selectedParts.length > 1;
  const isActive = row.index === state.activePart;
  const result = element("div", "part-row");
  result.classList.toggle("is-in-group", row.isInGroup);
  result.classList.toggle("is-hidden", !row.part.isVisible);
  result.classList.toggle("is-picked", isOneOfSeveral);
  result.classList.toggle("is-active", isActive && state.selectedParts.length <= 1);
  result.setAttribute("role", "option");
  result.setAttribute("aria-selected", String(isPicked || isActive));
  result.append(
    nameWithMatch(row.part.name),
    element("span", "part-faces", formatCount(row.part.faces)),
    makeEye(row.part.isVisible, row.part.name),
  );
  return result;
}

function makeGroupRow(state, row) {
  const isAnyVisible = row.members.some((index) => state.parts[index].isVisible);
  const isAllPicked = row.members.every((index) => state.selectedParts.includes(index));
  const result = element("div", "part-row is-group");
  result.classList.toggle("is-hidden", !isAnyVisible);
  result.classList.toggle("is-picked", isAllPicked);
  result.setAttribute("role", "option");
  result.setAttribute("aria-selected", String(isAllPicked));
  result.setAttribute("aria-expanded", String(row.isOpen));
  const arrow = element("button", "group-arrow");
  arrow.type = "button";
  arrow.tabIndex = -1;
  arrow.append(icon(row.isOpen ? "arrow-down" : "arrow-right"));
  const arrowLabel = `${row.isOpen ? "Close" : "Open"} ${row.group.name}`;
  arrow.setAttribute("aria-label", arrowLabel);
  arrow.title = arrowLabel;
  result.append(
    arrow,
    nameWithMatch(row.group.name),
    element("span", "group-size", String(row.members.length)),
    element("span", "part-faces", formatCount(countFaces(state, row.members))),
    makeEye(isAnyVisible, row.group.name),
  );
  return result;
}

// ----- The list -----

// `run` runs an engine command, and `readState` returns the latest state.
export function partsList(run, readState) {
  const title = element("span", "muted");
  const totals = element("span", "muted");
  const search = document.createElement("input");
  search.type = "text";
  search.placeholder = "Find a part";
  search.setAttribute("aria-label", "Find a part");
  search.value = searchText;
  const foundCount = element("span", "muted");
  const searchBox = group("search-box", icon("find"), search, foundCount);
  searchBox.title = "Find a part";

  const scroller = element("div", "parts-scroller");
  scroller.tabIndex = 0;
  scroller.setAttribute("role", "listbox");
  scroller.setAttribute("aria-label", "Parts");
  scroller.setAttribute("aria-multiselectable", "true");
  const space = element("div", "parts-space");
  const pinnedGroup = element("div", "pinned-group");
  const emptyNote = element("p", "note");
  scroller.append(space);
  const actionBar = element("div", "parts-actions");

  let rows = [];
  let listed = [];

  const filterButton = iconButton("filter", "Show only some parts", showFilterMenu, {
    hint: () => "Show only some parts",
    isPressed: () => shownKind !== "all",
  });
  const groupButton = iconButton("new-group", "New group", () => groupPickedParts(run, readState()), {
    hint: () => withShortcut("Group the selected parts", "part-group"),
    isEnabled: (state) => state.parts.length > 0,
  });
  const closeButton = iconButton("close-groups", "Close or open all groups", closeOrOpenGroups, {
    hint: () => (openGroups.size > 0 ? "Close all groups" : "Open all groups"),
    isEnabled: (state) => state.groups.length > 0,
  });

  const result = element("section", "section parts-section");
  result.append(
    group("section-head", element("h3", "", "Parts"), title, totals),
    group("search-row", searchBox, filterButton, groupButton, closeButton),
    group("parts-frame", scroller, pinnedGroup, emptyNote),
    actionBar,
    makeGrip(result),
  );

  // ----- Keeping the list current -----

  function update(state) {
    title.textContent = formatCount(state.parts.length);
    totals.textContent = `${formatCount(countFaces(state, state.parts.keys()))} faces`;
    openGroupOfNewActivePart(state);
    const made = makeRows(state);
    rows = made.rows;
    listed = made.listed;
    foundCount.textContent = searchText === "" ? "" : `${formatCount(listed.length)} found`;
    space.style.height = `${rows.length * ROW_HEIGHT}px`;
    emptyNote.hidden = rows.length > 0;
    emptyNote.textContent = state.parts.length === 0
      ? "No parts yet. Add one from the Model tab."
      : "No part matches.";
    showNewActivePart(state);
    drawVisibleRows();
    drawActionBar(state);
  }

  // A part picked in the view may be inside a closed group.
  function openGroupOfNewActivePart(state) {
    const active = state.parts[state.activePart];
    const isNew = active !== undefined && lastActiveId !== null && active.id !== lastActiveId;
    if (isNew && active.group !== undefined && state.selectedParts.length <= 1) {
      openGroups.add(active.group);
    }
  }

  function showNewActivePart(state) {
    const active = state.parts[state.activePart];
    const activeId = active === undefined ? null : active.id;
    if (activeId === lastActiveId) {
      return;
    }
    lastActiveId = activeId;
    const place = rows.findIndex((row) => row.kind === "part" && row.index === state.activePart);
    if (place < 0) {
      return;
    }
    const top = place * ROW_HEIGHT;
    // The pinned group name covers the first row.
    const firstClear = scroller.scrollTop + (rows[place].isInGroup ? ROW_HEIGHT : 0);
    const lastClear = scroller.scrollTop + scroller.clientHeight - ROW_HEIGHT;
    if (top < firstClear || top > lastClear) {
      scroller.scrollTop = top - scroller.clientHeight / 2;
    }
  }

  function drawVisibleRows() {
    const state = readState();
    const firstSeen = Math.floor(scroller.scrollTop / ROW_HEIGHT);
    const seenCount = Math.ceil(scroller.clientHeight / ROW_HEIGHT);
    const first = Math.max(0, firstSeen - SPARE_ROWS);
    const last = Math.min(rows.length, firstSeen + seenCount + SPARE_ROWS);
    space.replaceChildren();
    for (let place = first; place < last; place += 1) {
      const row = rows[place];
      const drawn = row.kind === "group" ? makeGroupRow(state, row) : makePartRow(state, row);
      drawn.dataset.place = place;
      drawn.style.top = `${place * ROW_HEIGHT}px`;
      space.append(drawn);
    }
    drawPinnedGroup(state, firstSeen);
  }

  // Keeps the name of the group at the top while its parts scroll past.
  function drawPinnedGroup(state, firstSeen) {
    pinnedGroup.replaceChildren();
    const topRow = rows[firstSeen];
    const isScrolledIntoGroup = topRow !== undefined && (topRow.isInGroup || (topRow.kind === "group" && topRow.isOpen));
    pinnedGroup.hidden = !isScrolledIntoGroup || scroller.scrollTop === 0;
    if (pinnedGroup.hidden) {
      return;
    }
    let place = firstSeen;
    while (rows[place].kind !== "group") {
      place -= 1;
    }
    const drawn = makeGroupRow(state, rows[place]);
    drawn.dataset.place = place;
    pinnedGroup.style.width = `${space.clientWidth}px`;
    pinnedGroup.append(drawn);
  }

  // What can be done with all selected parts, or with everything that was found.
  function drawActionBar(state) {
    // During a search the bar is about what was found, until some of it is selected.
    const isSelectionListed = state.selectedParts.every((index) => listed.includes(index));
    const isSeveral = state.selectedParts.length > 1 && isSelectionListed;
    const isFound = isNarrowed() && listed.length > 0;
    actionBar.hidden = !isSeveral && !isFound;
    actionBar.replaceChildren();
    if (actionBar.hidden) {
      return;
    }
    const indexes = isSeveral ? state.selectedParts : listed;
    actionBar.append(
      element("strong", "", `${formatCount(indexes.length)} ${isSeveral ? "selected" : "found"}`),
      element("span", "muted", `${formatCount(countFaces(state, indexes))} faces`),
    );
    const isAnyVisible = indexes.some((index) => state.parts[index].isVisible);
    const showOrHide = wordButton(isAnyVisible ? "Hide" : "Show", () => showParts(indexes, !isAnyVisible));
    if (isSeveral) {
      actionBar.append(
        wordButton("Group", () => groupPickedParts(run, readState())),
        showOrHide,
        wordButton("Delete", () => run("part delete")),
      );
    } else {
      actionBar.append(wordButton("Select all", () => pickParts(listed)), showOrHide);
    }
  }

  // ----- What the rows do -----

  function pickParts(indexes) {
    if (indexes.length > 0) {
      run(`select parts ${indexes.join(" ")}`);
    }
  }

  function showParts(indexes, isVisible) {
    run(`parts show ${isVisible ? 1 : 0} ${indexes.join(" ")}`);
  }

  // Adds rows to what is already selected, or takes them out again.
  function addOrRemove(indexes) {
    const picked = readState().selectedParts;
    const isAllPicked = indexes.every((index) => picked.includes(index));
    const others = picked.filter((index) => !indexes.includes(index));
    const wanted = isAllPicked ? others : [...indexes, ...others];
    if (wanted.length > 0) {
      pickParts(wanted);
    } else {
      run("select none");
    }
  }

  // Every listed part between the start of the range and this row.
  function pickRange(row) {
    const state = readState();
    const start = listed.findIndex((index) => state.parts[index].id === rangeStartId);
    const end = listed.indexOf(row.index);
    if (start < 0) {
      run(`select part ${row.index}`);
      return;
    }
    const range = listed.slice(Math.min(start, end), Math.max(start, end) + 1);
    // The clicked part comes first, because the first one becomes active.
    pickParts([row.index, ...range.filter((index) => index !== row.index)]);
  }

  function toggleGroup(groupId) {
    if (openGroups.has(groupId)) {
      openGroups.delete(groupId);
    } else {
      openGroups.add(groupId);
    }
    update(readState());
  }

  function closeOrOpenGroups() {
    const state = readState();
    const ids = openGroups.size > 0 ? [] : state.groups.map((known) => known.id);
    openGroups = new Set(ids);
    update(state);
  }

  function findRow(event) {
    const drawn = event.target.closest(".part-row");
    return drawn === null ? undefined : rows[Number(drawn.dataset.place)];
  }

  function clickRow(event) {
    const row = findRow(event);
    if (row === undefined) {
      return;
    }
    const indexes = row.kind === "group" ? row.members : [row.index];
    if (event.target.closest(".eye") !== null) {
      const isAnyVisible = indexes.some((index) => readState().parts[index].isVisible);
      showParts(indexes, !isAnyVisible);
      return;
    }
    if (event.target.closest(".group-arrow") !== null) {
      toggleGroup(row.group.id);
      return;
    }
    const isAdding = IS_MAC ? event.metaKey : event.ctrlKey;
    // The browser's own double-click event can't be used. Selecting replaces the
    // rows, so the event would go to a row that is no longer on the page.
    const isDoubleClick = event.detail === 2;
    if (isDoubleClick && !event.shiftKey && !isAdding) {
      rename(row);
      return;
    }
    if (event.shiftKey && row.kind === "part") {
      pickRange(row);
      return;
    }
    rangeStartId = readState().parts[indexes[0]].id;
    if (isAdding) {
      addOrRemove(indexes);
    } else {
      pickParts(indexes);
    }
  }

  async function rename(row) {
    const isGroup = row.kind === "group";
    const oldName = isGroup ? row.group.name : row.part.name;
    const newName = await askForName({
      title: isGroup ? "Rename group" : "Rename part",
      label: "Name",
      start: oldName,
      confirmLabel: "Rename",
    });
    if (newName === null) {
      return;
    }
    run(isGroup ? `group rename ${row.group.id} ${newName}` : `part rename ${row.index} ${newName}`);
  }

  // ----- Menus -----

  function showFilterMenu(event) {
    const choose = (kind) => () => {
      shownKind = kind;
      refreshFilter();
    };
    toggleMenuBelow(event.currentTarget, [
      { label: "All parts", isChosen: shownKind === "all", action: choose("all") },
      { label: "Only visible parts", isChosen: shownKind === "visible", action: choose("visible") },
      { label: "Only hidden parts", isChosen: shownKind === "hidden", action: choose("hidden") },
    ]);
  }

  function refreshFilter() {
    filterButton.setAttribute("aria-pressed", String(shownKind !== "all"));
    scroller.scrollTop = 0;
    update(readState());
  }

  function showRowMenu(event) {
    const row = findRow(event);
    if (row === undefined) {
      return;
    }
    event.preventDefault();
    const indexes = row.kind === "group" ? row.members : [row.index];
    // The menu is about all selected parts, unless another row was clicked.
    const isPicked = indexes.every((index) => readState().selectedParts.includes(index));
    if (!isPicked) {
      pickParts(indexes);
    }
    const state = readState();
    const isInGroup = state.selectedParts.some((index) => state.parts[index].group !== undefined);
    const groupRows = state.groups.map((known) => ({
      label: known.name,
      action: () => run(`group add ${known.id}`),
    }));
    const menuRows = [
      { label: "Rename...", action: () => rename(row) },
      { label: "Duplicate", action: () => run("part duplicate") },
      "line",
      { label: "New group...", action: () => groupPickedParts(run, readState()) },
      { label: "Move to group", rows: groupRows },
      { label: "Take out of group", action: isInGroup ? () => run("group leave") : undefined },
    ];
    if (row.kind === "group") {
      menuRows.push({ label: "Ungroup", action: () => run(`group remove ${row.group.id}`) });
    }
    menuRows.push("line", { label: "Delete", action: () => run("part delete") });
    showMenuAt(event.clientX, event.clientY, menuRows);
  }

  // The up and down keys go to the previous or next part.
  function pressKey(event) {
    const steps = { ArrowUp: -1, ArrowDown: 1 };
    const step = steps[event.key];
    if (step === undefined || listed.length === 0) {
      return;
    }
    event.preventDefault();
    const now = listed.indexOf(readState().activePart);
    const next = Math.max(0, Math.min(listed.length - 1, now + step));
    rangeStartId = readState().parts[listed[next]].id;
    run(`select part ${listed[next]}`);
  }

  search.addEventListener("input", () => {
    searchText = search.value.trim();
    scroller.scrollTop = 0;
    update(readState());
  });
  search.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      search.value = "";
      searchText = "";
      update(readState());
      search.blur();
    }
  });
  for (const holder of [scroller, pinnedGroup]) {
    holder.addEventListener("click", clickRow);
    holder.addEventListener("contextmenu", showRowMenu);
  }
  scroller.addEventListener("keydown", pressKey);
  scroller.addEventListener("scroll", drawVisibleRows);
  new ResizeObserver(drawVisibleRows).observe(scroller);

  readLatestState = readState;
  redraw = () => update(readState());
  onRefresh((state) => {
    // Opening another document clears the search.
    if (searchText === "" && document.activeElement !== search) {
      search.value = "";
    }
    update(state);
  });
  return result;
}

// The handle below the list. Drag it to make the list taller or shorter, or
// double-click it to let the list fill the free space again.
function makeGrip(listSection) {
  const grip = element("div", "parts-grip");
  grip.title = "Drag to resize. Double-click to reset.";

  function setHeight(height) {
    const isChosen = Number.isFinite(height) && height > 0;
    listSection.classList.toggle("has-chosen-height", isChosen);
    listSection.style.flexBasis = isChosen ? `${Math.max(height, SMALLEST_HEIGHT)}px` : "";
  }

  setHeight(Number(localStorage.getItem(HEIGHT_KEY)));
  grip.addEventListener("pointerdown", (event) => grip.setPointerCapture(event.pointerId));
  grip.addEventListener("pointermove", (event) => {
    if (grip.hasPointerCapture(event.pointerId)) {
      setHeight(event.clientY - listSection.getBoundingClientRect().top);
    }
  });
  grip.addEventListener("pointerup", () => {
    if (listSection.classList.contains("has-chosen-height")) {
      localStorage.setItem(HEIGHT_KEY, String(listSection.offsetHeight));
    }
  });
  grip.addEventListener("dblclick", () => {
    localStorage.removeItem(HEIGHT_KEY);
    setHeight(0);
  });
  return grip;
}
