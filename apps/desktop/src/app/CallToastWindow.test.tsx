import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { CallToastWindow } from "./CallToastWindow";

const apiMocks = vi.hoisted(() => ({
  getSettings: vi.fn().mockResolvedValue({
    retainAudioByDefault: true,
    theme: "light",
    activeProfile: "balanced",
    loopbackEndpoint: null,
  }),
  getAutoRecordStatus: vi.fn(),
  getActiveMeeting: vi.fn().mockResolvedValue(null),
  acceptAutoRecordPrompt: vi.fn().mockResolvedValue(null),
  ignoreAutoRecordPrompt: vi.fn().mockResolvedValue({}),
  discardMeeting: vi.fn().mockResolvedValue({ discarded: true }),
  focusMainWindow: vi.fn().mockResolvedValue({ focused: true }),
  onAutoRecordPrompt: vi.fn().mockResolvedValue(() => {}),
}));

vi.mock("@/shared/api", () => apiMocks);

describe("CallToastWindow", () => {
  it("hydrates pending ask prompt on cold mount and triggers Record or Ignore", async () => {
    apiMocks.getAutoRecordStatus.mockResolvedValue({
      phase: "prompting",
      enabled: true,
      mode: "ask",
      activeCall: { appId: "zoom", appLabel: "Zoom", processName: "zoom.us" },
      triggerSource: null,
      graceRemainingSecs: null,
      graceTotalSecs: 20,
      cooldownUntilMs: null,
      suppressedApps: [],
      suppressionNotice: null,
    });

    render(<CallToastWindow />);

    expect(await screen.findByText("Zoom detected")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Record" }));
    await waitFor(() => {
      expect(apiMocks.acceptAutoRecordPrompt).toHaveBeenCalledTimes(1);
    });
  });

  it("hydrates auto-started recording toast and triggers Discard", async () => {
    apiMocks.getAutoRecordStatus.mockResolvedValue({
      phase: "recording",
      enabled: true,
      mode: "auto",
      activeCall: { appId: "browser", appLabel: "Google Meet", processName: "Chrome" },
      triggerSource: "auto",
      graceRemainingSecs: null,
      graceTotalSecs: 20,
      cooldownUntilMs: null,
      suppressedApps: [],
      suppressionNotice: null,
    });
    apiMocks.getActiveMeeting.mockResolvedValue({
      meeting: {
        id: "mtg-auto-99",
        title: "Google Meet · 14:00",
        state: "recording",
        captureMode: "dual",
        startedAtMs: 1000,
        endedAtMs: null,
        audioRetained: true,
        audioPath: null,
        profileUsed: "balanced",
        detectedApp: "Google Meet",
      },
      segments: [],
      shorthand: [],
      enhanced: [],
    });

    render(<CallToastWindow />);

    expect(await screen.findByText("Recording · Google Meet")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Discard" }));
    await waitFor(() => {
      expect(apiMocks.discardMeeting).toHaveBeenCalledWith("mtg-auto-99");
    });
  });
});
