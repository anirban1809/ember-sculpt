// The menu bar. Each menu is a list of rows:
//   { label, shortcut, action }   something to click
//   { label, rows }               a menu inside the menu
//   "line"                        a dividing line
// A row with no action or rows is shown greyed out.

import { element } from "./controls.js";

let openMenu = null;

export function closeMenus() {
  if (openMenu !== null) {
    openMenu.list.remove();
    openMenu.title.setAttribute("aria-expanded", "false");
    openMenu = null;
  }
}

// `readRows` is called each time a menu opens, so its rows are always current.
export function buildMenuBar(container, menus) {
  for (const { label, readRows } of menus) {
    const holder = element("div", "menu");
    const title = element("button", "", label);
    title.type = "button";
    title.setAttribute("aria-haspopup", "true");
    title.setAttribute("aria-expanded", "false");

    async function show() {
      closeMenus();
      const list = makeList(await readRows());
      holder.append(list);
      title.setAttribute("aria-expanded", "true");
      openMenu = { title: title, list: list };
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
      const isAnotherOpen = openMenu !== null && openMenu.title !== title;
      if (isAnotherOpen) {
        show();
      }
    });
    holder.append(title);
    container.append(holder);
  }

  document.addEventListener("pointerdown", (event) => {
    if (openMenu !== null && event.target.closest(".menu") === null) {
      closeMenus();
    }
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      closeMenus();
    }
  });
}

function makeList(rows) {
  const list = element("div", "menu-list");
  list.setAttribute("role", "menu");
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
      choice.addEventListener("click", () => {
        closeMenus();
        row.action();
      });
    } else {
      choice.disabled = true;
    }
    list.append(holder);
  }
  return list;
}
