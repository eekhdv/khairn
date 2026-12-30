import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { PebbleDock } from "./PebbleDock";

describe("PebbleDock", () => {
  it("renders idle controls and switches to Armed watching pill without blocking Record", () => {
    const onStart = vi.fn();
    const onToggleAuto = vi.fn();
    const { rerender } = render(
      <PebbleDock
        isRecording={false}
        isArmed={false}
        saveFeedback="idle"
        elapsedMs={0}
        segmentCount={0}
        transcriptOpen={false}
        levels={{ micRms: 0, systemRms: 0, echoRisk: false }}
        captureMode="dual"
        shortcutLabel="⌘R"
        onStart={onStart}
        onStop={vi.fn()}
        onDiscard={vi.fn()}
        onToggleAuto={onToggleAuto}
        onToggleTranscript={vi.fn()}
        onCaptureModeChange={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Auto" }));
    expect(onToggleAuto).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Start recording" }));
    expect(onStart).toHaveBeenCalledTimes(1);

    rerender(
      <PebbleDock
        isRecording={false}
        isArmed={true}
        saveFeedback="idle"
        elapsedMs={0}
        segmentCount={0}
        transcriptOpen={false}
        levels={{ micRms: 0, systemRms: 0, echoRisk: false }}
        captureMode="dual"
        shortcutLabel="⌘R"
        onStart={onStart}
        onStop={vi.fn()}
        onDiscard={vi.fn()}
        onToggleAuto={onToggleAuto}
        onToggleTranscript={vi.fn()}
        onCaptureModeChange={vi.fn()}
      />,
    );

    expect(screen.getByText("✦ Watching")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Start recording" })).toBeEnabled();
  });

  it("morphs to recording readout with 3-stone cairn meter, transcript toggle, discard, and grace banner", () => {
    const onStop = vi.fn();
    const onDiscard = vi.fn();
    const onToggleTranscript = vi.fn();
    const onKeepRecording = vi.fn();
    const onStopNow = vi.fn();

    render(
      <PebbleDock
        isRecording={true}
        isArmed={true}
        saveFeedback="idle"
        elapsedMs={125_000}
        segmentCount={4}
        transcriptOpen={false}
        levels={{ micRms: 0.4, systemRms: 0.2, echoRisk: false }}
        captureMode="dual"
        shortcutLabel="⌘R"
        graceRemainingSecs={18}
        onStart={vi.fn()}
        onStop={onStop}
        onDiscard={onDiscard}
        onToggleAuto={vi.fn()}
        onToggleTranscript={onToggleTranscript}
        onCaptureModeChange={vi.fn()}
        onKeepRecording={onKeepRecording}
        onStopNow={onStopNow}
      />,
    );

    expect(screen.getByTestId("dock-timer")).toHaveTextContent("02:05");
    expect(screen.getByTestId("cairn-meter")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Live transcript, 4 segments/i }));
    expect(onToggleTranscript).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Discard recording" }));
    expect(onDiscard).toHaveBeenCalledTimes(1);

    expect(screen.getByRole("status")).toHaveTextContent("18s");
    fireEvent.click(screen.getByRole("button", { name: "Keep recording" }));
    expect(onKeepRecording).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Stop now" }));
    expect(onStopNow).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Stop recording" }));
    expect(onStop).toHaveBeenCalledTimes(1);
  });

  it("shows inline Saving and Saved feedback while disabling duplicate clicks", () => {
    const { rerender } = render(
      <PebbleDock
        isRecording={false}
        isArmed={false}
        saveFeedback="saving"
        elapsedMs={0}
        segmentCount={0}
        transcriptOpen={false}
        levels={{ micRms: 0, systemRms: 0, echoRisk: false }}
        captureMode="dual"
        shortcutLabel="⌘R"
        onStart={vi.fn()}
        onStop={vi.fn()}
        onDiscard={vi.fn()}
        onToggleAuto={vi.fn()}
        onToggleTranscript={vi.fn()}
        onCaptureModeChange={vi.fn()}
      />,
    );

    expect(screen.getByRole("button", { name: "Saving" })).toBeDisabled();

    rerender(
      <PebbleDock
        isRecording={false}
        isArmed={false}
        saveFeedback="saved"
        elapsedMs={0}
        segmentCount={0}
        transcriptOpen={false}
        levels={{ micRms: 0, systemRms: 0, echoRisk: false }}
        captureMode="dual"
        shortcutLabel="⌘R"
        onStart={vi.fn()}
        onStop={vi.fn()}
        onDiscard={vi.fn()}
        onToggleAuto={vi.fn()}
        onToggleTranscript={vi.fn()}
        onCaptureModeChange={vi.fn()}
      />,
    );

    expect(screen.getByRole("button", { name: "Saved" })).toBeDisabled();
  });
});
