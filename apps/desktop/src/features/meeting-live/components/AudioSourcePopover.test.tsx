import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { AudioSourcePopover } from "./AudioSourcePopover";

describe("AudioSourcePopover", () => {
  it("opens listbox, selects a source in idle state, and closes on Escape", () => {
    const onCaptureModeChange = vi.fn();

    render(
      <AudioSourcePopover
        captureMode="dual"
        isRecording={false}
        levels={{ micRms: 0, systemRms: 0, echoRisk: false }}
        onCaptureModeChange={onCaptureModeChange}
      />,
    );

    const trigger = screen.getByRole("button", { name: "Audio source" });
    expect(trigger).toHaveTextContent("Mic + System");
    expect(trigger).toHaveAttribute("aria-expanded", "false");

    fireEvent.click(trigger);
    expect(trigger).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("listbox", { name: "Select audio source" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("option", { name: /Mic only/ }));
    expect(onCaptureModeChange).toHaveBeenCalledWith("micOnly");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();

    fireEvent.click(trigger);
    fireEvent.keyDown(document, { key: "ArrowDown" });
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("supports arrow-key + Enter selection when idle", () => {
    const onCaptureModeChange = vi.fn();

    render(
      <AudioSourcePopover
        captureMode="dual"
        isRecording={false}
        levels={{ micRms: 0, systemRms: 0, echoRisk: false }}
        onCaptureModeChange={onCaptureModeChange}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Audio source" }));
    fireEvent.keyDown(document, { key: "ArrowDown" });
    fireEvent.keyDown(document, { key: "Enter" });
    expect(onCaptureModeChange).toHaveBeenCalledWith("micOnly");
  });

  it("locks switching and shows live channel status while recording", () => {
    const onCaptureModeChange = vi.fn();

    render(
      <AudioSourcePopover
        captureMode="dual"
        isRecording={true}
        levels={{ micRms: 0.12, systemRms: 0.08, echoRisk: false }}
        onCaptureModeChange={onCaptureModeChange}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Audio source" }));
    const micOnly = screen.getByRole("option", { name: /Mic only/ });
    expect(micOnly).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(micOnly);
    expect(onCaptureModeChange).not.toHaveBeenCalled();

    expect(screen.getByText("Self")).toBeInTheDocument();
    expect(screen.getByText("Remote")).toBeInTheDocument();
    expect(screen.getByText("Stop recording to change source")).toBeInTheDocument();
  });
});
