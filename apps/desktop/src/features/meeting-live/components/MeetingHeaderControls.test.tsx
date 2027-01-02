import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { MeetingHeaderControls } from "./MeetingHeaderControls";
import { isRefusalSummary } from "./meetingSummaryGuard";

describe("MeetingHeaderControls", () => {
  it("shows Last meeting strip popover, keeps top bar quiet on Meeting, and shows Stop pill on other views", () => {
    const onStop = vi.fn();
    const onOpenLastMeeting = vi.fn();

    const { rerender } = render(
      <MeetingHeaderControls
        title="Weekly Sync"
        activeSection="live"
        sidebarOpen={false}
        isRecording={false}
        elapsedMs={0}
        lastMeeting={{
          id: "m-1",
          title: "Design Critique",
          state: "stopped",
          captureMode: "dual",
          startedAtMs: new Date(2026, 11, 29, 11, 44).getTime(),
          endedAtMs: new Date(2026, 11, 29, 11, 44, 9).getTime(),
          audioRetained: true,
          segmentCount: 0,
          shorthandCount: 0,
          summary: "The provided transcript contains only a greeting.",
        }}
        onStop={onStop}
        onToggleSidebar={vi.fn()}
        onOpenLastMeeting={onOpenLastMeeting}
      />,
    );

    expect(
      isRefusalSummary("The provided transcript contains only a greeting."),
    ).toBe(true);
    expect(screen.getByTestId("sidebar-toggle-divider")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Last meeting:/i }));
    expect(screen.getByText("Design Critique")).toBeInTheDocument();
    expect(screen.getByText("9s · Audio only")).toBeInTheDocument();
    expect(screen.queryByText(/The provided transcript/i)).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Open in History/i }));
    expect(onOpenLastMeeting).toHaveBeenCalledWith("m-1");

    rerender(
      <MeetingHeaderControls
        title="Weekly Sync"
        activeSection="history"
        sidebarOpen={true}
        isRecording={true}
        isMac={false}
        elapsedMs={12_000}
        onStop={onStop}
        onToggleSidebar={vi.fn()}
        onToggleQa={vi.fn()}
      />,
    );

    expect(screen.queryByTestId("sidebar-toggle-divider")).not.toBeInTheDocument();
    expect(screen.getByText("History")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Collapse sidebar" })).toHaveAttribute(
      "title",
      "Collapse sidebar (Ctrl+\\)",
    );
    fireEvent.click(screen.getByRole("button", { name: /Stop/ }));
    expect(onStop).toHaveBeenCalledTimes(1);
  });

  it("shows Next calendar chip only when idle with an upcoming event and starts pre-titled recording", () => {
    const onStartCalendarEvent = vi.fn();
    const upcoming = {
      uid: "ev-1",
      title: "Product Sync",
      startMs: new Date(2026, 11, 31, 14, 0).getTime(),
      endMs: new Date(2026, 11, 31, 14, 30).getTime(),
      attendees: ["Alex Mercer"],
      sourceLabel: "Work",
    };

    const { rerender } = render(
      <MeetingHeaderControls
        title="Untitled Meeting"
        activeSection="live"
        sidebarOpen={false}
        isRecording={false}
        elapsedMs={0}
        nextEvent={upcoming}
        onStop={vi.fn()}
        onToggleSidebar={vi.fn()}
        onStartCalendarEvent={onStartCalendarEvent}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: /Next meeting: Product Sync/i }));
    expect(screen.getByText("Alex Mercer")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Start recording" }));
    expect(onStartCalendarEvent).toHaveBeenCalledWith(upcoming);

    rerender(
      <MeetingHeaderControls
        title="Product Sync"
        activeSection="live"
        sidebarOpen={false}
        isRecording={true}
        elapsedMs={5_000}
        nextEvent={upcoming}
        onStop={vi.fn()}
        onToggleSidebar={vi.fn()}
        onStartCalendarEvent={onStartCalendarEvent}
      />,
    );
    expect(screen.queryByRole("button", { name: /Next meeting:/i })).not.toBeInTheDocument();
  });
});
