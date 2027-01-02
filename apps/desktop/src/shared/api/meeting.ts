import { callIpc, subscribeIpc } from "./client";
import type {
  AudioLevels,
  CaptureMode,
  DiscardMeetingResponse,
  MeetingDetail,
  MeetingDetailPayload,
  MeetingSpeaker,
  MeetingState,
  MeetingSummary,
  MeetingSummaryEvent,
  RecordingTrigger,
} from "./types";

const mockMeetings: MeetingSummary[] = [];

export async function startMeeting(input: {
  title?: string;
  captureMode: CaptureMode;
  resumeDraftMeetingId?: string;
  triggerSource?: RecordingTrigger;
  detectedApp?: string;
}): Promise<MeetingSummary> {
  return callIpc<MeetingSummary>(
    "meeting_start",
    { input },
    () => {
      if (input.resumeDraftMeetingId) {
        const draft = mockMeetings.find((m) => m.id === input.resumeDraftMeetingId);
        if (draft && draft.state === "stopped" && draft.segmentCount === 0) {
          draft.title = input.title?.trim() || draft.title;
          draft.state = "recording";
          draft.captureMode = input.captureMode;
          draft.startedAtMs = Date.now();
          draft.endedAtMs = null;
          draft.audioRetained = true;
          return { ...draft };
        }
      }
      const created: MeetingSummary = {
        id: `local-${Date.now()}`,
        title: input.title?.trim() || "Untitled Meeting",
        state: "recording",
        captureMode: input.captureMode,
        startedAtMs: Date.now(),
        endedAtMs: null,
        audioRetained: true,
        segmentCount: 0,
        shorthandCount: 0,
      };
      mockMeetings.unshift(created);
      return created;
    },
  );
}

export async function getActiveMeeting(): Promise<MeetingDetailPayload | null> {
  return callIpc<MeetingDetailPayload | null>(
    "meeting_get_active",
    undefined,
    () => {
      const recording = mockMeetings.find((m) => m.state === "recording" || m.state === "paused");
      if (!recording) return null;
      return {
        meeting: {
          id: recording.id,
          title: recording.title,
          state: recording.state,
          captureMode: recording.captureMode,
          startedAtMs: recording.startedAtMs,
          endedAtMs: recording.endedAtMs,
          audioRetained: recording.audioRetained,
          audioPath: null,
          profileUsed: "balanced",
        },
        segments: [],
        shorthand: [],
        enhanced: [],
      };
    },
  );
}

export async function setQuickNotesPinned(pinned: boolean): Promise<{ pinned: boolean }> {
  return callIpc<{ pinned: boolean }>(
    "meeting_set_quick_notes_pin",
    { input: { pinned } },
    () => ({ pinned }),
  );
}

export async function focusMainWindow(): Promise<{ focused: boolean }> {
  return callIpc<{ focused: boolean }>(
    "meeting_focus_main",
    undefined,
    () => ({ focused: true }),
  );
}

export async function pauseMeeting(meetingId: string): Promise<MeetingSummary> {
  return callIpc<MeetingSummary>(
    "meeting_pause",
    { input: { meetingId } },
    () => {
      const found = mockMeetings.find((m) => m.id === meetingId);
      if (found) {
        found.state = "paused";
        found.activeDurationMs = Math.max(0, Date.now() - found.startedAtMs);
        return { ...found };
      }
      return {
        id: meetingId,
        title: "Untitled Meeting",
        state: "paused",
        captureMode: "replay",
        startedAtMs: Date.now(),
        endedAtMs: null,
        audioRetained: true,
        segmentCount: 0,
        shorthandCount: 0,
        activeDurationMs: 0,
      };
    },
  );
}

export async function resumeMeeting(meetingId: string): Promise<MeetingSummary> {
  return callIpc<MeetingSummary>(
    "meeting_resume",
    { input: { meetingId } },
    () => {
      const found = mockMeetings.find((m) => m.id === meetingId);
      if (found) {
        found.state = "recording";
        return { ...found };
      }
      return {
        id: meetingId,
        title: "Untitled Meeting",
        state: "recording",
        captureMode: "replay",
        startedAtMs: Date.now(),
        endedAtMs: null,
        audioRetained: true,
        segmentCount: 0,
        shorthandCount: 0,
        activeDurationMs: 0,
      };
    },
  );
}

export async function renameMeetingSpeaker(
  meetingId: string,
  speakerId: string,
  label: string,
): Promise<MeetingSpeaker[]> {
  return callIpc<MeetingSpeaker[]>(
    "meeting_rename_speaker",
    { input: { meetingId, speakerId, label } },
    () => [{ meetingId, speakerId, label: label.trim() }],
  );
}

export async function stopMeeting(meetingId: string): Promise<MeetingSummary> {
  return callIpc<MeetingSummary>(
    "meeting_stop",
    { input: { meetingId } },
    () => {
      const found = mockMeetings.find((m) => m.id === meetingId);
      if (!found) {
        return {
          id: meetingId,
          title: "Untitled Meeting",
          state: "stopped",
          captureMode: "replay",
          startedAtMs: Date.now(),
          endedAtMs: Date.now(),
          audioRetained: true,
          segmentCount: 0,
          shorthandCount: 0,
        };
      }
      found.state = "stopped";
      found.endedAtMs = Date.now();
      return { ...found };
    },
  );
}

export async function discardMeeting(meetingId: string): Promise<DiscardMeetingResponse> {
  return callIpc<DiscardMeetingResponse>(
    "meeting_discard",
    { input: { meetingId } },
    () => {
      const idx = mockMeetings.findIndex((m) => m.id === meetingId);
      if (idx >= 0) {
        mockMeetings.splice(idx, 1);
      }
      return { discarded: true, suppressedApp: null, suppressionNotice: null };
    },
  );
}

export async function listMeetings(limit = 50): Promise<MeetingSummary[]> {
  return callIpc<MeetingSummary[]>("meeting_list", { input: { limit } }, () => [...mockMeetings]);
}

export async function getMeetingDetail(meetingId: string): Promise<MeetingDetailPayload> {
  return callIpc<MeetingDetailPayload>(
    "meeting_get",
    { input: { meetingId } },
    () => {
      const found = mockMeetings.find((m) => m.id === meetingId);
      return {
        meeting: {
          id: meetingId,
          title: found?.title ?? "Untitled Meeting",
          state: found?.state ?? "stopped",
          captureMode: found?.captureMode ?? "replay",
          startedAtMs: found?.startedAtMs ?? Date.now(),
          endedAtMs: found?.endedAtMs ?? null,
          audioRetained: found?.audioRetained ?? true,
          audioPath: null,
          profileUsed: "balanced",
        },
        segments: [],
        shorthand: [],
        enhanced: [],
      };
    },
  );
}

export async function deleteMeeting(
  meetingId: string,
  deleteAudio: boolean,
): Promise<{ deleted: boolean }> {
  return callIpc<{ deleted: boolean }>(
    "meeting_delete",
    { input: { meetingId, deleteAudio } },
    () => {
      const idx = mockMeetings.findIndex((m) => m.id === meetingId);
      if (idx >= 0) {
        mockMeetings.splice(idx, 1);
      }
      return { deleted: true };
    },
  );
}

export async function deleteMeetingAudio(meetingId: string): Promise<MeetingDetail> {
  return callIpc<MeetingDetail>(
    "meeting_delete_audio",
    { input: { meetingId } },
    () => {
      const found = mockMeetings.find((m) => m.id === meetingId);
      if (found) {
        found.audioRetained = false;
      }
      return {
        id: meetingId,
        title: found?.title ?? "Untitled Meeting",
        state: found?.state ?? "stopped",
        captureMode: found?.captureMode ?? "replay",
        startedAtMs: found?.startedAtMs ?? Date.now(),
        endedAtMs: found?.endedAtMs ?? null,
        audioRetained: false,
        audioPath: null,
        profileUsed: "balanced",
      };
    },
  );
}

export async function createDraftMeeting(title?: string): Promise<MeetingSummary> {
  return callIpc<MeetingSummary>(
    "meeting_create_draft",
    { input: { title } },
    () => {
      const ts = Date.now();
      const created: MeetingSummary = {
        id: `draft-${ts}`,
        title: title?.trim() || "Untitled Notes",
        state: "stopped",
        captureMode: "micOnly",
        startedAtMs: ts,
        endedAtMs: ts,
        audioRetained: false,
        segmentCount: 0,
        shorthandCount: 0,
      };
      mockMeetings.unshift(created);
      return created;
    },
  );
}

export async function renameMeeting(
  meetingId: string,
  title: string,
  detectedApp?: string,
): Promise<MeetingDetail> {
  return callIpc<MeetingDetail>(
    "meeting_rename",
    { input: { meetingId, title, detectedApp } },
    () => {
      const clean = title.trim();
      const finalTitle =
        detectedApp && !clean.toLowerCase().includes(detectedApp.toLowerCase())
          ? `${clean} · ${detectedApp}`
          : clean;
      const found = mockMeetings.find((m) => m.id === meetingId);
      if (found) {
        found.title = finalTitle;
      }
      return {
        id: meetingId,
        title: finalTitle,
        state: found?.state ?? "stopped",
        captureMode: found?.captureMode ?? "micOnly",
        startedAtMs: found?.startedAtMs ?? Date.now(),
        endedAtMs: found?.endedAtMs ?? null,
        audioRetained: found?.audioRetained ?? false,
        audioPath: null,
        profileUsed: "balanced",
      };
    },
  );
}

export async function openMeetingAudioFolder(meetingId: string): Promise<{ opened: boolean }> {
  return callIpc<{ opened: boolean }>(
    "meeting_open_audio_folder",
    { input: { meetingId } },
    () => ({ opened: true }),
  );
}

export function onAudioLevels(
  handler: (payload: AudioLevels & { meetingId: string }) => void,
) {
  return subscribeIpc("khairn://meeting/audio-levels", handler);
}

export function onMeetingStateChanged(
  handler: (payload: { meetingId: string; state: MeetingState; elapsedMs: number }) => void,
) {
  return subscribeIpc("khairn://meeting/state-changed", handler);
}

export function onMeetingSummary(handler: (payload: MeetingSummaryEvent) => void) {
  return subscribeIpc("khairn://meeting/summary", handler);
}

export function onSpeakersChanged(
  handler: (payload: { meetingId: string; speakers: MeetingSpeaker[] }) => void,
) {
  return subscribeIpc("khairn://meeting/speakers-changed", handler);
}
