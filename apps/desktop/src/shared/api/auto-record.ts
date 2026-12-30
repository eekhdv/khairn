import { callIpc, subscribeIpc } from "./client";
import type {
  AutoRecordPromptPayload,
  AutoRecordStatus,
  MeetingSummary,
  MicMeterPayload,
} from "./types";

const defaultStatus: AutoRecordStatus = {
  phase: "idle",
  enabled: false,
  mode: "ask",
  activeCall: null,
  triggerSource: null,
  graceRemainingSecs: null,
  graceTotalSecs: 20,
  cooldownUntilMs: null,
  suppressedApps: [],
  suppressionNotice: null,
};

export async function getAutoRecordStatus(): Promise<AutoRecordStatus> {
  return callIpc<AutoRecordStatus>("auto_record_get_status", undefined, () => ({
    ...defaultStatus,
  }));
}

export async function acceptAutoRecordPrompt(): Promise<MeetingSummary | null> {
  return callIpc<MeetingSummary | null>("auto_record_accept_prompt", undefined, () => null);
}

export async function ignoreAutoRecordPrompt(): Promise<AutoRecordStatus> {
  return callIpc<AutoRecordStatus>("auto_record_ignore_prompt", undefined, () => ({
    ...defaultStatus,
  }));
}

export async function keepAutoRecording(): Promise<AutoRecordStatus> {
  return callIpc<AutoRecordStatus>("auto_record_keep_recording", undefined, () => ({
    ...defaultStatus,
    phase: "recording",
  }));
}

export async function stopAutoRecordingNow(): Promise<MeetingSummary | null> {
  return callIpc<MeetingSummary | null>("auto_record_stop_now", undefined, () => null);
}

export async function unsuppressAutoRecordApp(appId: string): Promise<AutoRecordStatus> {
  return callIpc<AutoRecordStatus>(
    "auto_record_unsuppress_app",
    { input: { appId } },
    () => ({ ...defaultStatus }),
  );
}

export async function startMicMeter(): Promise<{ active: boolean; reusedRecording: boolean }> {
  return callIpc<{ active: boolean; reusedRecording: boolean }>(
    "audio_start_mic_meter",
    undefined,
    () => ({ active: false, reusedRecording: false }),
  );
}

export async function stopMicMeter(): Promise<{ ok: boolean }> {
  return callIpc<{ ok: boolean }>("audio_stop_mic_meter", undefined, () => ({ ok: true }));
}

export function onAutoRecordState(handler: (status: AutoRecordStatus) => void) {
  return subscribeIpc("khairn://auto-record/state", handler);
}

export function onAutoRecordPrompt(handler: (payload: AutoRecordPromptPayload) => void) {
  return subscribeIpc("khairn://auto-record/prompt", handler);
}

export function onMicMeterLevel(handler: (payload: MicMeterPayload) => void) {
  return subscribeIpc("khairn://audio/mic-meter", handler);
}

export function onTrayNavigate(handler: (payload: { section: string }) => void) {
  return subscribeIpc("khairn://app/navigate", handler);
}
