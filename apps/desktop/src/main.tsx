import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/tokens.css";
import "./styles/global.css";
import { App } from "./app/App";
import { CallToastWindow } from "./app/CallToastWindow";
import { QuickNotesWindow } from "./app/QuickNotesWindow";

const windowParam =
  typeof window !== "undefined"
    ? new URLSearchParams(window.location.search).get("window")
    : null;

if (typeof document !== "undefined" && windowParam) {
  document.documentElement.dataset.window = windowParam;
}

const rootEl = document.getElementById("root");
if (rootEl) {
  createRoot(rootEl).render(
    <StrictMode>
      {windowParam === "quick-notes" ? (
        <QuickNotesWindow />
      ) : windowParam === "call-toast" ? (
        <CallToastWindow />
      ) : (
        <App />
      )}
    </StrictMode>,
  );
}
