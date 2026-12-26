import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { MeetingHistoryView } from "./MeetingHistoryView";

describe("MeetingHistoryView", () => {
  it("opens archive review on meeting click and preserves transcript/notes after audio removal", () => {
    const onDeleteAudio = vi.fn();
    const onSelectMeeting = vi.fn();
    const onCloseDetail = vi.fn();

    render(
      <MeetingHistoryView
        meetings={[
          {
            id: "m-1",
            title: "Architecture Sync",
            state: "stopped",
            captureMode: "replay",
            startedAtMs: 1_000,
            endedAtMs: 5_000,
            audioRetained: true,
            segmentCount: 1,
            shorthandCount: 1,
          },
        ]}
        searchHits={[]}
        selectedDetail={{
          meeting: {
            id: "m-1",
            title: "Architecture Sync",
            state: "stopped",
            captureMode: "replay",
            startedAtMs: 1_000,
            endedAtMs: 5_000,
            audioRetained: false,
            audioPath: null,
            profileUsed: "balanced",
          },
          segments: [
            {
              id: "seg-1",
              meetingId: "m-1",
              speaker: "remoteParticipants",
              text: "Keep SQLite local.",
              startMs: 0,
              endMs: 2_000,
              isFinal: true,
            },
          ],
          shorthand: [
            {
              id: "sh-1",
              meetingId: "m-1",
              orderIndex: 0,
              text: "sqlite decision",
              createdAtMs: 1_500,
              updatedAtMs: 1_500,
            },
          ],
          enhanced: [],
        }}
        onSearch={vi.fn()}
        onSelectMeeting={onSelectMeeting}
        onCloseDetail={onCloseDetail}
        onDeleteAudio={onDeleteAudio}
        onExportMarkdown={vi.fn()}
      />,
    );

    expect(screen.getByText("Audio removed")).toBeInTheDocument();
    expect(screen.getByText("sqlite decision")).toBeInTheDocument();
    expect(screen.getByText("Keep SQLite local.")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Back to History/i }));
    expect(onCloseDetail).toHaveBeenCalledTimes(1);
  });

  it("calls onSelectMeeting when clicking a meeting title button in archive list", () => {
    const onSelectMeeting = vi.fn();
    render(
      <MeetingHistoryView
        meetings={[
          {
            id: "m-2",
            title: "Design Critique",
            state: "stopped",
            captureMode: "dual",
            startedAtMs: 2_000,
            endedAtMs: 8_000,
            audioRetained: true,
            segmentCount: 3,
            shorthandCount: 2,
          },
        ]}
        searchHits={[]}
        selectedDetail={null}
        onSearch={vi.fn()}
        onSelectMeeting={onSelectMeeting}
        onCloseDetail={vi.fn()}
        onDeleteAudio={vi.fn()}
        onExportMarkdown={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Design Critique" }));
    expect(onSelectMeeting).toHaveBeenCalledWith("m-2");
  });
});
