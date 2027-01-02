export type CaptureMode = "dual" | "micOnly" | "replay";
export type MeetingState = "recording" | "paused" | "stopped";
export type RecordingTrigger = "manual" | "auto";
export type AutoRecordMode = "ask" | "auto";
export type AutoRecordPhase =
  | "idle"
  | "armed"
  | "prompting"
  | "recording"
  | "paused"
  | "endingGrace"
  | "cooldown";
export type Speaker = "selfUser" | "remoteParticipants";
export type HardwareProfile = "lite" | "balanced" | "pro";
export type ThemePreference = "system" | "light" | "dark";
export type SttLanguage = "auto" | "en" | "ru";
export type DiffOpKind = "equal" | "insert";
export type CitationSourceKind = "transcriptSegment" | "knowledgeChunk";

export interface IpcError {
  code: string;
  message: string;
  retryable: boolean;
  details?: Record<string, unknown>;
}

export interface IpcErrorInfo {
  code?: string;
  message: string;
  retryable: boolean;
}

export interface WatchedAppRule {
  id: string;
  label: string;
  enabled: boolean;
  isCustom: boolean;
}

export interface DetectedCall {
  appId: string;
  appLabel: string;
  processName: string;
  pid?: number | null;
}

export interface AutoRecordStatus {
  phase: AutoRecordPhase;
  enabled: boolean;
  mode: AutoRecordMode;
  activeCall: DetectedCall | null;
  triggerSource: RecordingTrigger | null;
  graceRemainingSecs: number | null;
  graceTotalSecs: number;
  cooldownUntilMs: number | null;
  suppressedApps: string[];
  suppressionNotice: string | null;
}

export interface AutoRecordPromptPayload {
  kind: "ask" | "autoStarted" | "discarded" | "hidden";
  appLabel: string;
  meetingId: string | null;
  message: string;
  autoHideMs: number;
}

export interface MicMeterPayload {
  micRms: number;
}

export interface DiscardMeetingResponse {
  discarded: boolean;
  suppressedApp: string | null;
  suppressionNotice: string | null;
}

export interface MeetingSummary {
  id: string;
  title: string;
  state: MeetingState;
  captureMode: CaptureMode;
  startedAtMs: number;
  endedAtMs: number | null;
  audioRetained: boolean;
  segmentCount: number;
  shorthandCount: number;
  summary?: string | null;
  triggerSource?: RecordingTrigger;
  detectedApp?: string | null;
  activeDurationMs?: number | null;
}

export interface MeetingDetail {
  id: string;
  title: string;
  state: MeetingState;
  captureMode: CaptureMode;
  startedAtMs: number;
  endedAtMs: number | null;
  audioRetained: boolean;
  audioPath: string | null;
  profileUsed: string;
  summary?: string | null;
  triggerSource?: RecordingTrigger;
  detectedApp?: string | null;
  activeDurationMs?: number | null;
  calendarEventUid?: string | null;
  calendarAttendees?: string[];
}

export interface MeetingSpeaker {
  meetingId: string;
  speakerId: string;
  label: string;
}

export type CalendarSourceKind = "icsPath" | "macosEventKit" | "loopbackUrl";

export interface CalendarSourceConfig {
  id: string;
  kind: CalendarSourceKind;
  label: string;
  pathOrUrl: string;
  enabled: boolean;
}

export interface CalendarEvent {
  uid: string;
  title: string;
  startMs: number;
  endMs: number;
  attendees: string[];
  location?: string | null;
  sourceLabel: string;
}

export interface CalendarUpcomingResponse {
  events: CalendarEvent[];
  nextEvent: CalendarEvent | null;
  macosPermission: "authorized" | "notDetermined" | "denied" | "unsupported";
  warnings: string[];
}

export interface MeetingSummaryEvent {
  meetingId: string;
  summary: string | null;
  status: "generating" | "ready" | "error";
}

export interface MeetingDetailPayload {
  meeting: MeetingDetail;
  segments: TranscriptSegment[];
  shorthand: ShorthandBlock[];
  enhanced: EnhancedBlock[];
  speakers?: MeetingSpeaker[];
}

export interface MeetingSearchHit {
  meetingId: string;
  title: string;
  snippet: string;
  matchedAtMs: number;
  source: string;
}

export interface AudioLevels {
  micRms: number;
  systemRms: number;
  echoRisk: boolean;
}

export interface TranscriptSegment {
  id: string;
  meetingId: string;
  speaker: Speaker;
  text: string;
  startMs: number;
  endMs: number;
  isFinal: boolean;
  speakerId?: string | null;
  speakerLabel?: string | null;
}

export interface ShorthandBlock {
  id: string;
  meetingId: string;
  orderIndex: number;
  text: string;
  createdAtMs: number;
  updatedAtMs: number;
}

export interface ShorthandChangedEvent {
  meetingId: string;
  action: "upserted" | "deleted";
  block?: ShorthandBlock | null;
  blockId: string;
}

export interface DiffOp {
  kind: DiffOpKind;
  text: string;
}

export interface EnhancedBlock {
  id: string;
  shorthandBlockId: string;
  meetingId: string;
  revision: number;
  content: string;
  diffOps: DiffOp[];
  sourceSegmentIds: string[];
  modelId: string;
  createdAtMs: number;
}

export interface Citation {
  id: string;
  sourceKind: CitationSourceKind;
  sourceId: string;
  span: string;
  quoteExcerpt: string;
}

export interface ContextCard {
  id: string;
  meetingId: string;
  title: string;
  summary: string;
  citations: Citation[];
  pinned: boolean;
  dismissed: boolean;
  createdAtMs: number;
}

export interface KnowledgeSource {
  id: string;
  path: string;
  label: string;
  contentHash?: string;
  status: "pending" | "indexed" | "error";
  errorMessage?: string | null;
  updatedAtMs?: number;
}

export type QaScope = "currentMeeting" | "knowledgeBase" | "all";

export interface QaAnswer {
  requestId: string;
  answer: string;
  citations: Citation[];
  grounded: boolean;
}

export interface RankedChunkHit {
  chunkId: string;
  sourceId: string;
  score: number;
  snippet: string;
}

export interface KbIndexProgressEvent {
  sourceId: string;
  status: "pending" | "indexed" | "error";
  processedFiles: number;
  totalFiles: number;
  updatedChunks: number;
  prunedChunks: number;
  errorMessage?: string | null;
}

export interface UserSettings {
  retainAudioByDefault: boolean;
  theme: ThemePreference;
  activeProfile: HardwareProfile;
  loopbackEndpoint: string | null;
  sttLanguage?: SttLanguage;
  openQuickNotesOnRecord?: boolean;
  autoRecordEnabled?: boolean;
  autoRecordMode?: AutoRecordMode;
  autoRecordGraceSecs?: number;
  watchedApps?: WatchedAppRule[];
  suppressedApps?: string[];
  followDeviceSwitches?: boolean;
  calendarEnabled?: boolean;
  calendarAutoTitle?: boolean;
  calendarSources?: CalendarSourceConfig[];
  diarizationEnabled?: boolean;
}

export interface ProfilePackStatus {
  profile: HardwareProfile;
  sttInstalled: boolean;
  llmInstalled: boolean;
  embeddingInstalled: boolean;
  diarizerInstalled?: boolean;
  fullyInstalled: boolean;
  totalSizeMb: number;
  missingSizeMb: number;
}

export interface HardwareProfileProbe {
  os: string;
  arch: string;
  logicalCpus: number;
  totalMemoryMb?: number;
  gpuVendor?: string | null;
  acceleration?: string;
  recommendedProfile: HardwareProfile;
}

export interface InstalledModel {
  id: string;
  runtime: string;
  role: string;
  path: string;
  sizeBytes: number;
  blake3Prefix: string;
}

export interface SchedulerSnapshot {
  p0: number;
  p1: number;
  p2: number;
  p3: number;
  total: number;
}

export interface RuntimeStatus {
  activeProfile: HardwareProfile;
  activeBackend: string;
  sttReady: boolean;
  llmReady: boolean;
  embedderReady: boolean;
  diarizerReady?: boolean;
  schedulerDepth: number;
  scheduler: SchedulerSnapshot;
}

export type ModelInstallTarget = "whisperBase" | "whisperSmall" | "ollamaRecommended";

export interface ModelInstallProgress {
  target: string;
  stage: string;
  message: string;
  error?: string | null;
  downloadedBytes?: number | null;
  totalBytes?: number | null;
  percent?: number | null;
  speedMbps?: number | null;
}

export interface ModelInstallResponse {
  installed: boolean;
  target: string;
  message: string;
  installedPath: string | null;
}

export interface ImportedModelResponse {
  imported: boolean;
  filename: string | null;
  models: InstalledModel[];
}

export interface SavedMarkdownResponse {
  status: "saved" | "queued";
  savedPath: string | null;
  filename: string;
  markdown: string | null;
}

export interface MarkdownExportedEvent {
  meetingId: string;
  savedPath: string;
  filename: string;
}
