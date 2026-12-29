import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { TranscriptBar } from "./TranscriptBar";

describe("TranscriptBar", () => {
  it("renders partial segments with muted partial styling and final segments cleanly", () => {
    render(
      <TranscriptBar
        segments={[
          {
            id: "seg-1",
            meetingId: "m-1",
            speaker: "selfUser",
            text: "Final confirmed note",
            startMs: 0,
            endMs: 2000,
            isFinal: true,
          },
          {
            id: "seg-2",
            meetingId: "m-1",
            speaker: "remoteParticipants",
            text: "Typing in progress...",
            startMs: 2500,
            endMs: 3000,
            isFinal: false,
          },
        ]}
        levels={{ micRms: 0.1, systemRms: 0.12, echoRisk: true }}
        isOpen={true}
        onToggle={vi.fn()}
      />,
    );

    const finalEl = screen.getByText("Final confirmed note");
    const partialEl = screen.getByText("Typing in progress...");
    expect(finalEl).not.toHaveAttribute("data-partial", "true");
    expect(partialEl).toHaveAttribute("data-partial", "true");
    expect(screen.getByText("Headphones recommended")).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Live transcript" })).toHaveAttribute(
      "tabindex",
      "0",
    );
    expect(screen.getAllByText("(audio detected)")).toHaveLength(2);
  });

  it("hides echo hint when echoRisk is false", () => {
    render(
      <TranscriptBar
        segments={[]}
        levels={{ micRms: 0.0, systemRms: 0.0, echoRisk: false }}
        isOpen={false}
        onToggle={vi.fn()}
      />,
    );
    expect(screen.queryByText("Headphones recommended")).not.toBeInTheDocument();
  });
});
