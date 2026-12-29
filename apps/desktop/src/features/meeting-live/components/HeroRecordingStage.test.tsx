import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { HeroRecordingStage } from "./HeroRecordingStage";

describe("HeroRecordingStage", () => {
  it("renders idle circular Record button with caption, shortcut badge, and source chip", () => {
    const onStart = vi.fn();

    render(
      <HeroRecordingStage
        isRecording={false}
        elapsedMs={0}
        levels={{ micRms: 0, systemRms: 0, echoRisk: false }}
        captureMode="dual"
        shortcutLabel="⌘R"
        onStart={onStart}
        onStop={vi.fn()}
        onCaptureModeChange={vi.fn()}
      />,
    );

    const recordBtn = screen.getByRole("button", { name: "Start recording" });
    expect(recordBtn).toHaveAttribute("data-recording", "false");
    expect(screen.getByText("Start recording")).toBeInTheDocument();
    expect(screen.getByText("⌘R")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Audio source" })).toHaveTextContent("Mic + System");
    expect(screen.queryByTestId("hero-waveform")).not.toBeInTheDocument();

    fireEvent.click(recordBtn);
    expect(onStart).toHaveBeenCalledTimes(1);
  });

  it("morphs into active Stop button with tabular timer, waveform, and Stop readout", () => {
    const onStop = vi.fn();

    render(
      <HeroRecordingStage
        isRecording={true}
        elapsedMs={263_000}
        levels={{ micRms: 0.2, systemRms: 0.14, echoRisk: false }}
        captureMode="dual"
        shortcutLabel="Ctrl+R"
        onStart={vi.fn()}
        onStop={onStop}
        onCaptureModeChange={vi.fn()}
      />,
    );

    const stopBtn = screen.getByRole("button", { name: "Stop recording" });
    expect(stopBtn).toHaveAttribute("data-recording", "true");
    expect(screen.getByText("04:23")).toBeInTheDocument();
    expect(screen.getByTestId("hero-waveform").children).toHaveLength(7);
    expect(screen.getByText("Stop")).toBeInTheDocument();
    expect(screen.getByText("Ctrl+R")).toBeInTheDocument();

    fireEvent.click(stopBtn);
    expect(onStop).toHaveBeenCalledTimes(1);
  });
});
