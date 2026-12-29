import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { QuickNotesWindow } from "./QuickNotesWindow";

vi.mock("@/shared/api", () => ({
  getSettings: vi.fn().mockResolvedValue({
    retainAudioByDefault: true,
    theme: "light",
    activeProfile: "balanced",
    loopbackEndpoint: null,
    sttLanguage: "auto",
    openQuickNotesOnRecord: true,
  }),
  getActiveMeeting: vi.fn().mockResolvedValue({
    meeting: {
      id: "m-live",
      title: "Product Sync",
      state: "recording",
      captureMode: "dual",
      startedAtMs: Date.now() - 5_000,
      endedAtMs: null,
      audioRetained: true,
      audioPath: null,
      profileUsed: "balanced",
    },
    segments: [],
    shorthand: [
      {
        id: "sh-1",
        meetingId: "m-live",
        orderIndex: 0,
        text: "Initial agenda",
        createdAtMs: 1,
        updatedAtMs: 1,
      },
    ],
    enhanced: [],
  }),
  upsertShorthandBlock: vi.fn().mockImplementation(async (input) => ({
    id: input.blockId ?? "sh-2",
    meetingId: input.meetingId,
    orderIndex: input.orderIndex,
    text: input.text,
    createdAtMs: 2,
    updatedAtMs: 2,
  })),
  deleteShorthandBlock: vi.fn().mockResolvedValue({ deleted: true }),
  setQuickNotesPinned: vi.fn().mockImplementation(async (pinned: boolean) => ({ pinned })),
  focusMainWindow: vi.fn().mockResolvedValue({ focused: true }),
  onMeetingStateChanged: vi.fn().mockResolvedValue(() => {}),
  onAudioLevels: vi.fn().mockResolvedValue(() => {}),
  onShorthandChanged: vi.fn().mockResolvedValue(() => {}),
}));

describe("QuickNotesWindow", () => {
  it("renders live recording indicator, toggles pin state, adds shorthand, and supports undo", async () => {
    render(<QuickNotesWindow />);

    expect(await screen.findByText("Product Sync")).toBeInTheDocument();
    expect(screen.getByText("Recording")).toBeInTheDocument();
    expect(screen.getByText("Initial agenda")).toBeInTheDocument();

    const pinBtn = screen.getByRole("button", { name: "Pinned" });
    expect(pinBtn).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(pinBtn);
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Pin" })).toHaveAttribute("aria-pressed", "false"),
    );

    const input = screen.getByLabelText("Add quick note");
    fireEvent.change(input, { target: { value: "Follow up on QA" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(await screen.findByText("Follow up on QA")).toBeInTheDocument();

    const removeButtons = screen.getAllByRole("button", { name: "Remove bullet" });
    expect(removeButtons[0]).toBeDefined();
    if (removeButtons[0]) {
      fireEvent.click(removeButtons[0]);
    }
    expect(await screen.findByText("Bullet removed")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect(await screen.findByText("Initial agenda")).toBeInTheDocument();
  });
});
