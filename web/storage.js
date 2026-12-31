// Keeps documents inside the browser, and handles opening and downloading files.

const DATABASE_NAME = "ember-model";
const STORE_NAME = "documents";
const LAST_DOCUMENT_KEY = "ember-model-last-document";

function openDatabase() {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DATABASE_NAME, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE_NAME);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

// Runs one action on the stored documents and waits for its result.
async function useStore(mode, action) {
  const database = await openDatabase();
  return new Promise((resolve, reject) => {
    const request = action(database.transaction(STORE_NAME, mode).objectStore(STORE_NAME));
    request.onsuccess = () => {
      database.close();
      resolve(request.result);
    };
    request.onerror = () => {
      database.close();
      reject(request.error);
    };
  });
}

export async function saveInBrowser(name, text) {
  await useStore("readwrite", (store) => store.put(text, name));
  localStorage.setItem(LAST_DOCUMENT_KEY, name);
}

export function loadFromBrowser(name) {
  return useStore("readonly", (store) => store.get(name));
}

export function listSavedNames() {
  return useStore("readonly", (store) => store.getAllKeys());
}

export function readLastDocumentName() {
  return localStorage.getItem(LAST_DOCUMENT_KEY);
}

export function download(fileName, text) {
  const address = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  const link = document.createElement("a");
  link.href = address;
  link.download = fileName;
  link.click();
  URL.revokeObjectURL(address);
}

// Asks for a file. Calls `useFile` with its name and text if one was chosen.
export function pickFile(ending, useFile) {
  const picker = document.getElementById("file-picker");
  picker.accept = ending;
  picker.value = "";
  picker.onchange = async () => {
    const file = picker.files[0];
    if (file !== undefined) {
      useFile(file.name, await file.text());
    }
  };
  picker.click();
}
