import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

// jsdom does not implement native <dialog> showModal/close methods by default.
if (typeof HTMLDialogElement !== "undefined") {
  if (typeof HTMLDialogElement.prototype.showModal !== "function") {
    HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) {
      if (!this.open) {
        this.setAttribute("open", "");
      }
    };
  }
  if (typeof HTMLDialogElement.prototype.close !== "function") {
    HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) {
      if (this.open) {
        this.removeAttribute("open");
        this.dispatchEvent(new Event("close"));
      }
    };
  }
}

afterEach(() => {
  cleanup();
});
