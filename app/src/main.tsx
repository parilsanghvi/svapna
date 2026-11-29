import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { AppStore } from "./model/store";
import { tauriRelay } from "./relay/tauri";
import { App } from "./ui/App";
import "./styles.css";

const root = document.getElementById("root");
if (root === null) {
  throw new Error("index.html has no #root element");
}

// S14: the page's own context menu (with Refresh) only shows over editable text or a selection; reload keys do nothing.
document.addEventListener("contextmenu", (e) => {
  const target = e.target;
  const editable =
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLInputElement ||
    (target instanceof HTMLElement && target.isContentEditable);
  const selected = (window.getSelection()?.toString() ?? "") !== "";
  if (!editable && !selected) {
    e.preventDefault();
  }
});
document.addEventListener("keydown", (e) => {
  const key = e.key.toLowerCase();
  if (key === "f5" || (e.ctrlKey && key === "r")) {
    e.preventDefault();
  }
});

const store = new AppStore(tauriRelay());

createRoot(root).render(
  <StrictMode>
    <App store={store} />
  </StrictMode>,
);
