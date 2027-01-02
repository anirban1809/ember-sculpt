// Chooses between the dark and the light theme. The colours of both are at the
// top of style.css, and renderer.js has the ones for the 3D view.

const STORAGE_KEY = "ember-model-theme";

// What can be chosen in the menu, as [value, label] pairs.
export const THEME_CHOICES = [["dark", "Dark"], ["light", "Light"], ["system", "Match System"]];

const systemIsLight = window.matchMedia("(prefers-color-scheme: light)");
let chosenTheme = readSavedTheme();
let onChange = () => {};

function readSavedTheme() {
  const saved = localStorage.getItem(STORAGE_KEY);
  const isKnown = THEME_CHOICES.some(([value]) => value === saved);
  return isKnown ? saved : "dark";
}

export function readChosenTheme() {
  return chosenTheme;
}

// The theme on screen now: "dark" or "light".
export function readShownTheme() {
  if (chosenTheme === "system") {
    return systemIsLight.matches ? "light" : "dark";
  }
  return chosenTheme;
}

export function chooseTheme(theme) {
  chosenTheme = theme;
  localStorage.setItem(STORAGE_KEY, theme);
  showTheme();
}

// `change` runs each time another theme is shown.
export function onThemeChange(change) {
  onChange = change;
}

function showTheme() {
  document.documentElement.dataset.theme = readShownTheme();
  onChange();
}

systemIsLight.addEventListener("change", showTheme);
showTheme();
