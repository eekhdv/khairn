import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { MeetingHistoryView } from "./MeetingHistoryView";

describe("MeetingHistoryView", () => {
  it("opens archive review, picks highest revision, and confirms destructive actions via More menu", () => {
    const onRenameMeeting = vi.fn();
    const onOpenAudioFolder = vi.fn();
    const onDeleteMeeting = vi.fn();
    const onDeleteAudio = vi.fn();
    const onCloseDetail = vi.fn();

    render(
      <MeetingHistoryView
        meetings={[]}
        searchHits={[]}
        selectedDetail={{
          meeting: {
            id: "m-1",
            title: "Architecture Sync",
            state: "stopped",
            captureMode: "replay",
            startedAtMs: new Date(2026, 11, 27, 14, 0).getTime(),
            endedAtMs: new Date(2026, 11, 27, 14, 15).getTime(),
            audioRetained: true,
            audioPath: "/recordings/m-1.wav",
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
          enhanced: [
            {
              id: "e-2",
              shorthandBlockId: "sh-1",
              meetingId: "m-1",
              revision: 2,
              content: "Latest revision text",
              diffOps: [{ kind: "equal", text: "Latest revision text" }],
              sourceSegmentIds: [],
              modelId: "local",
              createdAtMs: 2_000,
            },
            {
              id: "e-1",
              shorthandBlockId: "sh-1",
              meetingId: "m-1",
              revision: 1,
              content: "Older revision text",
              diffOps: [{ kind: "equal", text: "Older revision text" }],
              sourceSegmentIds: [],
              modelId: "local",
              createdAtMs: 1_600,
            },
          ],
        }}
        onSearch={vi.fn()}
        onSelectMeeting={vi.fn()}
        onCloseDetail={onCloseDetail}
        onRenameMeeting={onRenameMeeting}
        onDeleteMeeting={onDeleteMeeting}
        onOpenAudioFolder={onOpenAudioFolder}
        onDeleteAudio={onDeleteAudio}
        onExportMarkdown={vi.fn()}
      />,
    );

    expect(screen.getByText(/1 segment\b/)).toBeInTheDocument();
    expect(screen.getByText("Latest revision text")).toBeInTheDocument();
    expect(screen.queryByText("Older revision text")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Architecture Sync" }));
    const input = screen.getByLabelText("Edit meeting title");
    fireEvent.change(input, { target: { value: "SQLite Review" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onRenameMeeting).toHaveBeenCalledWith("m-1", "SQLite Review");

    fireEvent.click(screen.getByRole("button", { name: /More/ }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Open audio folder" }));
    expect(onOpenAudioFolder).toHaveBeenCalledWith("m-1");

    fireEvent.click(screen.getByRole("button", { name: /More/ }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Delete meeting…" }));
    expect(onDeleteMeeting).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog", { name: 'Delete "Architecture Sync"?' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Delete meeting" }));
    expect(onDeleteMeeting).toHaveBeenCalledWith("m-1");

    fireEvent.click(screen.getByRole("button", { name: /Back to History/i }));
    expect(onCloseDetail).toHaveBeenCalledTimes(1);
  });

  it("supports clicking meeting row title, renaming, and confirming audio deletion", () => {
    const onSelectMeeting = vi.fn();
    const onRenameMeeting = vi.fn();
    const onDeleteAudio = vi.fn();
    render(
      <MeetingHistoryView
        meetings={[
          {
            id: "m-2",
            title: "Design Critique",
            state: "stopped",
            captureMode: "dual",
            startedAtMs: new Date(2026, 11, 27, 10, 0).getTime(),
            endedAtMs: new Date(2026, 11, 27, 10, 20).getTime(),
            audioRetained: true,
            segmentCount: 1,
            shorthandCount: 2,
          },
        ]}
        searchHits={[]}
        selectedDetail={null}
        onSearch={vi.fn()}
        onSelectMeeting={onSelectMeeting}
        onCloseDetail={vi.fn()}
        onRenameMeeting={onRenameMeeting}
        onDeleteAudio={onDeleteAudio}
        onExportMarkdown={vi.fn()}
      />,
    );

    expect(screen.getByText(/1 segment\b/)).toBeInTheDocument();
    expect(screen.getByText(/20m/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Design Critique" }));
    expect(onSelectMeeting).toHaveBeenCalledWith("m-2");

    fireEvent.click(screen.getByRole("button", { name: "Rename Design Critique" }));
    const input = screen.getByLabelText("Rename meeting title");
    fireEvent.change(input, { target: { value: "Weekly Design Critique" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onRenameMeeting).toHaveBeenCalledWith("m-2", "Weekly Design Critique");

    fireEvent.click(screen.getByRole("button", { name: "Delete audio" }));
    expect(onDeleteAudio).not.toHaveBeenCalled();
    const audioDialog = screen.getByRole("dialog", { name: 'Delete recording for "Design Critique"?' });
    fireEvent.click(within(audioDialog).getByRole("button", { name: "Delete audio" }));
    expect(onDeleteAudio).toHaveBeenCalledWith("m-2");
  });

  it("shows non-blocking queued export status with Export now bypass when summarizing", () => {
    const onExportWithoutSummary = vi.fn();
    render(
      <MeetingHistoryView
        meetings={[]}
        searchHits={[]}
        selectedDetail={{
          meeting: {
            id: "m-3",
            title: "Standup",
            state: "stopped",
            captureMode: "dual",
            startedAtMs: new Date(2026, 11, 29, 9, 0).getTime(),
            endedAtMs: new Date(2026, 11, 29, 9, 10).getTime(),
            audioRetained: true,
            audioPath: null,
            profileUsed: "balanced",
          },
          segments: [],
          shorthand: [],
          enhanced: [],
        }}
        summarizingMeetingId="m-3"
        queuedExportMeetingId="m-3"
        onSearch={vi.fn()}
        onSelectMeeting={vi.fn()}
        onCloseDetail={vi.fn()}
        onDeleteAudio={vi.fn()}
        onExportMarkdown={vi.fn()}
        onExportWithoutSummary={onExportWithoutSummary}
      />,
    );

    expect(screen.getByText("Exporting after summary…")).toBeInTheDocument();
    expect(screen.getByText("Finishing transcript and writing summary…")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Export now" }));
    expect(onExportWithoutSummary).toHaveBeenCalledWith("m-3");
  });
});
