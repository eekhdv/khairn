import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { LiveTranscriptFooter } from "./LiveTranscriptFooter";

describe("LiveTranscriptFooter", () => {
  it("shows live segment count and toggles inline transcript with partial styling", () => {
    const onToggle = vi.fn();

    const { rerender } = render(
      <LiveTranscriptFooter
        segments={[
          {
            id: "seg-1",
            meetingId: "m-1",
            speaker: "selfUser",
            text: "Confirmed neutral palette",
            startMs: 12_000,
            endMs: 15_000,
            isFinal: true,
          },
          {
            id: "seg-2",
            meetingId: "m-1",
            speaker: "remoteParticipants",
            text: "Checking audio levels...",
            startMs: 16_000,
            endMs: 18_000,
            isFinal: false,
          },
        ]}
        levels={{ micRms: 0.1, systemRms: 0.12, echoRisk: true }}
        isOpen={false}
        onToggle={onToggle}
      />,
    );

    const statusBtn = screen.getByRole("button", { name: "Transcribing live · 2 segments" });
    expect(statusBtn).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByText("Headphones recommended")).toBeInTheDocument();
    fireEvent.click(statusBtn);
    expect(onToggle).toHaveBeenCalledTimes(1);

    rerender(
      <LiveTranscriptFooter
        segments={[
          {
            id: "seg-1",
            meetingId: "m-1",
            speaker: "selfUser",
            text: "Confirmed neutral palette",
            startMs: 12_000,
            endMs: 15_000,
            isFinal: true,
          },
          {
            id: "seg-2",
            meetingId: "m-1",
            speaker: "remoteParticipants",
            text: "Checking audio levels...",
            startMs: 16_000,
            endMs: 18_000,
            isFinal: false,
          },
        ]}
        levels={{ micRms: 0.1, systemRms: 0.12, echoRisk: false }}
        isOpen={true}
        onToggle={onToggle}
      />,
    );

    expect(screen.queryByText("Headphones recommended")).not.toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Live transcript" })).toBeInTheDocument();
    expect(screen.getByText("Confirmed neutral palette")).not.toHaveAttribute("data-partial");
    expect(screen.getByText("Checking audio levels...")).toHaveAttribute("data-partial", "true");
  });

  it("shows missing Whisper hint and Open Settings button when STT is not ready", () => {
    const onOpenSettings = vi.fn();
    render(
      <LiveTranscriptFooter
        segments={[]}
        levels={{ micRms: 0, systemRms: 0, echoRisk: false }}
        isOpen={false}
        sttReady={false}
        onToggle={vi.fn()}
        onOpenSettings={onOpenSettings}
      />,
    );

    expect(
      screen.getByText("Recording locally · Install Whisper in Settings for live transcript"),
    ).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    expect(onOpenSettings).toHaveBeenCalledTimes(1);
  });
});
