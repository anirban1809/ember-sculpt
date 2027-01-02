// The app's own windows for short questions. They have the same three parts as
// the larger windows in index.html: a bar with the title, the contents, and a
// row of buttons.

import { button, element, group, icon } from "./controls.js";

// Every button with this attribute closes the window it is in.
const CLOSES_DIALOG = "data-closes-dialog";

export function connectCloseButtons() {
  document.addEventListener("click", (event) => {
    const closeButton = event.target.closest(`[${CLOSES_DIALOG}]`);
    if (closeButton !== null) {
      closeButton.closest("dialog").close();
    }
  });
}

// Asks for a name. The answer is null if the person cancels.
// question: title, label, start, note (optional) and confirmLabel.
export function askForName(question) {
  const field = document.createElement("input");
  field.type = "text";
  field.value = question.start;
  field.autocomplete = "off";
  field.spellcheck = false;
  const row = element("label", "text-field");
  row.append(element("span", "", question.label), field);
  const contents = [row];
  if (question.note !== undefined) {
    contents.push(element("p", "note", question.note));
  }

  const buttons = [
    { label: "Cancel", readAnswer: () => null },
    { label: question.confirmLabel, readAnswer: () => field.value.trim(), isMain: true },
  ];
  const { dialog, answer } = openQuestion(question.title, contents, buttons);
  const mainButton = dialog.querySelector(".is-main");
  field.addEventListener("input", () => {
    mainButton.disabled = field.value.trim() === "";
  });
  field.focus();
  field.select();
  return answer;
}

// Asks to choose one of the buttons. The answer is that button's `value`, or
// null if the person closes the window.
// question: title, text, and buttons with label, value, isMain and isAtStart.
export function askToChoose(question) {
  const buttons = question.buttons.map((choice) => ({ ...choice, readAnswer: () => choice.value }));
  const { dialog, answer } = openQuestion(question.title, [element("p", "", question.text)], buttons);
  dialog.querySelector(".is-main").focus();
  return answer;
}

// Each button has a label and readAnswer(). Pressing Return is the same as
// clicking the button with isMain. One with isAtStart is set apart on the left.
function openQuestion(title, contents, buttons) {
  const dialog = element("dialog", "question-dialog");
  dialog.setAttribute("aria-label", title);
  let chosenAnswer = null;

  const closeButton = button("", () => {}, { className: "icon-button" });
  closeButton.setAttribute("aria-label", "Close");
  closeButton.title = "Close";
  closeButton.setAttribute(CLOSES_DIALOG, "");
  closeButton.append(icon("close"));

  const footer = element("footer", "dialog-buttons");
  const form = element("form", "dialog-frame");
  for (const choice of buttons) {
    const choiceButton = element("button", "button", choice.label);
    choiceButton.type = choice.isMain ? "submit" : "button";
    choiceButton.classList.toggle("is-main", choice.isMain === true);
    choiceButton.classList.toggle("is-at-start", choice.isAtStart === true);
    const choose = () => {
      chosenAnswer = choice.readAnswer();
      dialog.close();
    };
    if (choice.isMain) {
      form.addEventListener("submit", (event) => {
        event.preventDefault();
        choose();
      });
    } else {
      choiceButton.addEventListener("click", choose);
    }
    footer.append(choiceButton);
  }

  const header = element("header", "dialog-title");
  header.append(element("h2", "", title), closeButton);
  form.append(header, group("dialog-contents", ...contents), footer);
  dialog.append(form);
  document.body.append(dialog);

  const answer = new Promise((resolve) => {
    dialog.addEventListener("close", () => {
      dialog.remove();
      resolve(chosenAnswer);
    });
  });
  dialog.showModal();
  return { dialog, answer };
}
