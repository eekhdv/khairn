import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/tokens.css";
import "./styles/global.css";
import { App } from "./app/App";
import { QuickNotesWindow } from "./app/QuickNotesWindow";

const isQuickNotes =
  typeof window !== "undefined" &&
  new URLSearchParams(window.location.search).get("window") === "quick-notes";

const rootEl = document.getElementById("root");
if (rootEl) {
  createRoot(rootEl).render(
    <StrictMode>{isQuickNotes ? <QuickNotesWindow /> : <App />}</StrictMode>,
  );
}
