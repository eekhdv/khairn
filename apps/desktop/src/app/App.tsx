import { useEffect, useRef, useState } from "react";
import { ContextCardPanel } from "@/features/context-cards";
import { HybridNotesCanvas } from "@/features/hybrid-notes";
import { KnowledgeBaseView } from "@/features/knowledge-base";
import { LiveQaPanel } from "@/features/live-qa";
import { MeetingHistoryView } from "@/features/meeting-history";
import {
  LiveTranscriptFooter,
  MeetingHeaderControls,
  PebbleDock,
  type DockSaveFeedback,
} from "@/features/meeting-live";
import { SettingsView } from "@/features/models-settings";
import {
  acceptAutoRecordPrompt,
  addKbSource,
  askQa,
  cancelModelInstall,
  cancelQa,
  cancelQueuedMarkdownExport,
  createDraftMeeting,
  deleteMeeting,
  deleteMeetingAudio,
  deleteShorthandBlock,
  discardMeeting,
  dismissContextCard,
  enhanceNotesNow,
  formatIpcError,
  getActiveMeeting,
  getAutoRecordStatus,
  getHardwareProbe,
  getMeetingDetail,
  getModelsStatus,
  getProfilePacks,
  getSettings,
  ignoreAutoRecordPrompt,
  importLocalModelFile,
  installProfileModels,
  keepAutoRecording,
  listContextCards,
  listInstalledModels,
  listKbSources,
  listMeetings,
  listTranscript,
  listUpcomingCalendarEvents,
  onAudioLevels,
  onAutoRecordPrompt,
  onAutoRecordState,
  onContextCard,
  onKbIndexProgress,
  onMarkdownExported,
  onMeetingStateChanged,
  onMeetingSummary,
  onMicMeterLevel,
  onModelInstallProgress,
  onModelsStatus,
  onNotesEnhanced,
  onQaComplete,
  onQaError,
  onQaToken,
  onShorthandChanged,
  onSpeakersChanged,
  onTranscriptSegment,
  onTrayNavigate,
  openMeetingAudioFolder,
  openModelsFolder,
  parseIpcError,
  pauseMeeting,
  pickCalendarIcsPath,
  pickKbPath,
  pinContextCard,
  reindexKbSource,
  removeKbSource,
  renameMeeting,
  renameMeetingSpeaker,
  requestMacosCalendarAccess,
  resumeMeeting,
  revealSavedMarkdownFile,
  saveNotesMarkdownFile,
  searchHistory,
  searchKb,
  selectHardwareProfile,
  setLoopbackEndpoint,
  startMeeting,
  startMicMeter,
  stopAutoRecordingNow,
  stopMeeting,
  stopMicMeter,
  unsuppressAutoRecordApp,
  updateSettings,
  upsertShorthandBlock,
  validateCalendarSource,
} from "@/shared/api";
import type {
  AudioLevels,
  AutoRecordMode,
  AutoRecordPromptPayload,
  AutoRecordStatus,
  CalendarEvent,
  CalendarSourceConfig,
  CaptureMode,
  ContextCard,
  EnhancedBlock,
  HardwareProfile,
  HardwareProfileProbe,
  InstalledModel,
  IpcErrorInfo,
  KnowledgeSource,
  MeetingDetailPayload,
  MeetingSearchHit,
  MeetingSpeaker,
  MeetingSummary,
  ModelInstallProgress,
  ProfilePackStatus,
  QaAnswer,
  QaScope,
  RankedChunkHit,
  RuntimeStatus,
  ShorthandBlock,
  SttLanguage,
  ThemePreference,
  TranscriptSegment,
  UserSettings,
  WatchedAppRule,
} from "@/shared/api/types";
import { formatMeetingDateTime } from "@/shared/lib/format-timestamp";
import { formatShortcutBadge, isMacPlatform } from "@/shared/lib/platform-shortcut";
import { Button } from "@/shared/ui/Button";
import { WorkspaceLayout, type NavSection } from "./WorkspaceLayout";

type ToastState =
  | { kind: "saved"; filename: string; path: string }
  | { kind: "exportQueued"; meetingId: string; filename: string }
  | { kind: "undoBullet"; block: ShorthandBlock }
  | { kind: "autoPrompt"; prompt: AutoRecordPromptPayload }
  | { kind: "notice"; title: string; message: string; tone?: "sage" | "coral" };

function applyThemeWithoutTransition(theme: ThemePreference) {
  const style = document.createElement("style");
  style.append(document.createTextNode("*,*::before,*::after{transition:none !important}"));
  document.head.append(style);
  document.documentElement.dataset.theme = theme;
  void document.body.offsetHeight;
  requestAnimationFrame(() => {
    requestAnimationFrame(() => style.remove());
  });
}

function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function App() {
  const [section, setSection] = useState<NavSection>("live");
  const previousSectionRef = useRef<Exclude<NavSection, "settings">>("live");
  const [sidebarExpanded, setSidebarExpanded] = useState(false);
  const [transcriptOpen, setTranscriptOpen] = useState(false);
  const [qaOpen, setQaOpen] = useState(false);

  const [title, setTitle] = useState("Untitled Meeting");
  const [captureMode, setCaptureMode] = useState<CaptureMode>(() =>
    typeof window !== "undefined" && "__TAURI_INTERNALS__" in window ? "dual" : "replay",
  );
  const [captureError, setCaptureError] = useState<IpcErrorInfo | null>(null);
  const [activeMeeting, setActiveMeeting] = useState<MeetingSummary | null>(null);
  const activeMeetingRef = useRef<MeetingSummary | null>(null);
  const [saveFeedback, setSaveFeedback] = useState<DockSaveFeedback>("idle");
  const [toast, setToast] = useState<ToastState | null>(null);
  const [elapsedMs, setElapsedMs] = useState(0);
  const [segments, setSegments] = useState<TranscriptSegment[]>([]);
  const [activeSpeakers, setActiveSpeakers] = useState<MeetingSpeaker[]>([]);
  const [activeCalendarAttendees, setActiveCalendarAttendees] = useState<string[]>([]);
  const [levels, setLevels] = useState<AudioLevels>({
    micRms: 0,
    systemRms: 0,
    echoRisk: false,
  });
  const [micMeterRms, setMicMeterRms] = useState(0);
  const [autoRecordStatus, setAutoRecordStatus] = useState<AutoRecordStatus | null>(null);

  const [shorthand, setShorthand] = useState<ShorthandBlock[]>([]);
  const shorthandRef = useRef<ShorthandBlock[]>([]);
  const preCallDraftLinesRef = useRef<string[]>([]);
  const draftPromiseRef = useRef<Promise<MeetingSummary> | null>(null);
  const startRef = useRef<() => void>(() => {});
  const stopRef = useRef<() => void>(() => {});
  const saveTimerRef = useRef<number | null>(null);
  const toastTimerRef = useRef<number | null>(null);
  const pauseToggleRef = useRef<() => void>(() => {});
  const clockRef = useRef<{ baseElapsedMs: number; startedWallMs: number }>({
    baseElapsedMs: 0,
    startedWallMs: Date.now(),
  });
  const [enhanced, setEnhanced] = useState<EnhancedBlock[]>([]);
  const [summarizingMeetingId, setSummarizingMeetingId] = useState<string | null>(null);
  const [queuedExportMeetingId, setQueuedExportMeetingId] = useState<string | null>(null);
  const [isEnhancing, setIsEnhancing] = useState(false);
  const [cards, setCards] = useState<ContextCard[]>([]);
  const [meetings, setMeetings] = useState<MeetingSummary[]>([]);
  const [searchHits, setSearchHits] = useState<MeetingSearchHit[]>([]);
  const [selectedDetail, setSelectedDetail] = useState<MeetingDetailPayload | null>(null);

  const [kbSources, setKbSources] = useState<KnowledgeSource[]>([]);
  const [kbHits, setKbHits] = useState<RankedChunkHit[]>([]);
  const [kbError, setKbError] = useState<string | null>(null);

  const [qaAnswer, setQaAnswer] = useState<QaAnswer | null>(null);
  const [qaStreaming, setQaStreaming] = useState("");
  const [qaLoading, setQaLoading] = useState(false);
  const [qaError, setQaError] = useState<string | null>(null);
  const activeQaRequestRef = useRef<string | null>(null);

  const [settings, setSettings] = useState<UserSettings>({
    retainAudioByDefault: true,
    theme: "system",
    activeProfile: "balanced",
    loopbackEndpoint: null,
    sttLanguage: "auto",
    openQuickNotesOnRecord: true,
    autoRecordEnabled: false,
    autoRecordMode: "ask",
    autoRecordGraceSecs: 20,
    followDeviceSwitches: true,
  });
  const [probe, setProbe] = useState<HardwareProfileProbe | null>(null);
  const [runtimeStatus, setRuntimeStatus] = useState<RuntimeStatus | null>(null);
  const [installedModels, setInstalledModels] = useState<InstalledModel[]>([]);
  const [profilePacks, setProfilePacks] = useState<ProfilePackStatus[]>([]);
  const [installProgress, setInstallProgress] = useState<ModelInstallProgress | null>(null);
  const [isInstallingModel, setIsInstallingModel] = useState(false);
  const [nextCalendarEvent, setNextCalendarEvent] = useState<CalendarEvent | null>(null);
  const [macosCalendarPerm, setMacosCalendarPerm] = useState<
    "authorized" | "notDetermined" | "denied" | "unsupported"
  >("unsupported");
  const enhanceTimerRef = useRef<number | null>(null);
  const themeInitializedRef = useRef(false);

  const showTransientNotice = (
    noticeTitle: string,
    message: string,
    tone: "sage" | "coral" = "sage",
    autoHideMs = 4500,
  ) => {
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
      toastTimerRef.current = null;
    }
    setToast({ kind: "notice", title: noticeTitle, message, tone });
    if (autoHideMs > 0) {
      toastTimerRef.current = window.setTimeout(() => {
        toastTimerRef.current = null;
        setToast((prev) => (prev?.kind === "notice" ? null : prev));
      }, autoHideMs);
    }
  };

  const refreshModelState = async () => {
    const [models, packs, status, nextSettings] = await Promise.all([
      listInstalledModels(),
      getProfilePacks(),
      getModelsStatus(),
      getSettings(),
    ]);
    setInstalledModels(models);
    setProfilePacks(packs);
    setRuntimeStatus(status);
    setSettings(nextSettings);
  };

  const hydrateActiveMeeting = async () => {
    const detail = await getActiveMeeting();
    if (!detail) return;
    const summary: MeetingSummary = {
      id: detail.meeting.id,
      title: detail.meeting.title,
      state: detail.meeting.state,
      captureMode: detail.meeting.captureMode,
      startedAtMs: detail.meeting.startedAtMs,
      endedAtMs: detail.meeting.endedAtMs,
      audioRetained: detail.meeting.audioRetained,
      segmentCount: detail.segments.length,
      shorthandCount: detail.shorthand.length,
      summary: detail.meeting.summary,
      triggerSource: detail.meeting.triggerSource,
      detectedApp: detail.meeting.detectedApp,
      activeDurationMs: detail.meeting.activeDurationMs,
    };
    activeMeetingRef.current = summary;
    setActiveMeeting(summary);
    setTitle(summary.title);
    setSegments(detail.segments);
    setActiveSpeakers(detail.speakers ?? []);
    setActiveCalendarAttendees(detail.meeting.calendarAttendees ?? []);
    shorthandRef.current = detail.shorthand;
    setShorthand(detail.shorthand);
    setEnhanced(detail.enhanced);
    const base =
      typeof summary.activeDurationMs === "number"
        ? summary.activeDurationMs
        : Math.max(0, Date.now() - summary.startedAtMs);
    clockRef.current = { baseElapsedMs: base, startedWallMs: Date.now() };
    setElapsedMs(base);
    setMeetings(await listMeetings());
  };

  const resetMeetingSheet = () => {
    activeMeetingRef.current = null;
    shorthandRef.current = [];
    preCallDraftLinesRef.current = [];
    setActiveMeeting(null);
    setTitle("Untitled Meeting");
    setShorthand([]);
    setEnhanced([]);
    setSegments([]);
    setActiveSpeakers([]);
    setActiveCalendarAttendees([]);
    setCards([]);
    clockRef.current = { baseElapsedMs: 0, startedWallMs: Date.now() };
    setElapsedMs(0);
    setTranscriptOpen(false);
  };

  const selectSection = (next: NavSection) => {
    if (next !== "settings") {
      previousSectionRef.current = next;
    } else {
      void refreshModelState();
    }
    setSection(next);
  };

  const toggleSettingsSection = () => {
    if (section === "settings") {
      setSection(previousSectionRef.current);
    } else {
      void refreshModelState();
      setSection("settings");
    }
  };

  useEffect(() => {
    activeMeetingRef.current = activeMeeting;
  }, [activeMeeting]);

  useEffect(() => {
    shorthandRef.current = shorthand;
  }, [shorthand]);

  useEffect(() => {
    if (!themeInitializedRef.current) {
      themeInitializedRef.current = true;
      document.documentElement.dataset.theme = settings.theme;
      return;
    }
    applyThemeWithoutTransition(settings.theme);
  }, [settings.theme]);

  useEffect(() => {
    if (settings.theme !== "system" || typeof window.matchMedia !== "function") return;
    const mql = window.matchMedia("(prefers-color-scheme: dark)");
    const handleOsThemeChange = () => applyThemeWithoutTransition("system");
    mql.addEventListener("change", handleOsThemeChange);
    return () => mql.removeEventListener("change", handleOsThemeChange);
  }, [settings.theme]);

  useEffect(() => {
    let active = true;
    void getSettings().then((s) => {
      if (active) setSettings(s);
    });
    void getAutoRecordStatus().then((st) => {
      if (active) setAutoRecordStatus(st);
    });
    void getHardwareProbe().then((p) => {
      if (active) setProbe(p);
    });
    void getModelsStatus().then((st) => {
      if (active) setRuntimeStatus(st);
    });
    void listInstalledModels().then((list) => {
      if (active) setInstalledModels(list);
    });
    void getProfilePacks().then((packs) => {
      if (active) setProfilePacks(packs);
    });
    void listMeetings().then((list) => {
      if (active) setMeetings(list);
    });
    void listKbSources().then((list) => {
      if (active) setKbSources(list);
    });
    return () => {
      active = false;
      if (enhanceTimerRef.current !== null) window.clearTimeout(enhanceTimerRef.current);
      if (saveTimerRef.current !== null) window.clearTimeout(saveTimerRef.current);
      if (toastTimerRef.current !== null) window.clearTimeout(toastTimerRef.current);
    };
  }, []);

  // Live microphone check runs strictly while Settings is open and no recording is active.
  const isRecording = activeMeeting?.state === "recording";
  const isPaused = activeMeeting?.state === "paused";
  const isActiveSession = isRecording || isPaused;

  useEffect(() => {
    if (!settings.calendarEnabled) {
      setNextCalendarEvent(null);
      return;
    }
    let mounted = true;
    const pollCalendar = () => {
      void listUpcomingCalendarEvents(24)
        .then((res) => {
          if (!mounted) return;
          setNextCalendarEvent(res.nextEvent);
          setMacosCalendarPerm(res.macosPermission);
        })
        .catch(() => {});
    };
    pollCalendar();
    const timer = window.setInterval(pollCalendar, 60_000);
    return () => {
      mounted = false;
      window.clearInterval(timer);
    };
  }, [settings.calendarEnabled, settings.calendarSources]);
  useEffect(() => {
    if (section !== "settings" || isActiveSession) {
      setMicMeterRms(0);
      return;
    }
    let mounted = true;
    void startMicMeter().catch(() => {
      if (mounted) setMicMeterRms(0);
    });
    return () => {
      mounted = false;
      setMicMeterRms(0);
      void stopMicMeter();
    };
  }, [section, isActiveSession]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setToast((prev) =>
          prev?.kind === "notice" || prev?.kind === "saved" || prev?.kind === "autoPrompt"
            ? null
            : prev,
        );
        return;
      }
      if (!(event.metaKey || event.ctrlKey)) return;
      const key = event.key.toLowerCase();
      if (event.key === "\\") {
        event.preventDefault();
        setSidebarExpanded((v) => !v);
      } else if (event.key === ",") {
        event.preventDefault();
        toggleSettingsSection();
      } else if (key === "t") {
        event.preventDefault();
        setTranscriptOpen((v) => !v);
      } else if (key === "k") {
        event.preventDefault();
        setQaOpen((v) => !v);
      } else if (key === "r" && event.shiftKey && !event.altKey) {
        if (section === "settings") return;
        const st = activeMeetingRef.current?.state;
        if (st === "recording" || st === "paused") {
          event.preventDefault();
          pauseToggleRef.current();
        }
      } else if (key === "r" && !event.shiftKey && !event.altKey) {
        if (section === "settings") return;
        event.preventDefault();
        const st = activeMeetingRef.current?.state;
        if (st === "recording" || st === "paused") {
          stopRef.current();
        } else {
          startRef.current();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  useEffect(() => {
    if (!activeMeeting || activeMeeting.state !== "recording") return;
    const timer = window.setInterval(() => {
      setElapsedMs(
        Math.max(0, clockRef.current.baseElapsedMs + (Date.now() - clockRef.current.startedWallMs)),
      );
    }, 1000);
    return () => window.clearInterval(timer);
  }, [activeMeeting]);

  useEffect(() => {
    let active = true;
    const unlisteners: (() => void)[] = [];
    const track = (promise: Promise<() => void>) => {
      void promise.then((fn) => {
        if (active) unlisteners.push(fn);
        else fn();
      });
    };

    track(
      onMeetingStateChanged((payload) => {
        if (!active) return;
        if (payload.state === "recording") {
          clockRef.current = {
            baseElapsedMs: Math.max(0, payload.elapsedMs),
            startedWallMs: Date.now(),
          };
          setElapsedMs(Math.max(0, payload.elapsedMs));
          if (activeMeetingRef.current?.id === payload.meetingId) {
            setActiveMeeting((prev) =>
              prev && prev.id === payload.meetingId
                ? { ...prev, state: "recording", activeDurationMs: payload.elapsedMs }
                : prev,
            );
          } else {
            void hydrateActiveMeeting();
          }
        } else if (payload.state === "paused") {
          clockRef.current = {
            baseElapsedMs: Math.max(0, payload.elapsedMs),
            startedWallMs: Date.now(),
          };
          setElapsedMs(Math.max(0, payload.elapsedMs));
          if (activeMeetingRef.current?.id === payload.meetingId) {
            setActiveMeeting((prev) =>
              prev && prev.id === payload.meetingId
                ? { ...prev, state: "paused", activeDurationMs: payload.elapsedMs }
                : prev,
            );
          } else {
            void hydrateActiveMeeting();
          }
        } else if (activeMeetingRef.current?.id === payload.meetingId) {
          void listMeetings().then((list) => {
            if (active) setMeetings(list);
          });
          resetMeetingSheet();
        }
      }),
    );

    track(
      onAutoRecordState((status) => {
        if (!active) return;
        setAutoRecordStatus(status);
        setSettings((prev) => ({
          ...prev,
          autoRecordEnabled: status.enabled,
          autoRecordMode: status.mode,
          suppressedApps: status.suppressedApps,
        }));
      }),
    );

    track(
      onAutoRecordPrompt((prompt) => {
        if (!active) return;
        if (prompt.kind === "hidden") {
          setToast((prev) => (prev?.kind === "autoPrompt" ? null : prev));
          return;
        }
        if (toastTimerRef.current !== null) {
          window.clearTimeout(toastTimerRef.current);
          toastTimerRef.current = null;
        }
        setToast({ kind: "autoPrompt", prompt });
        if (prompt.autoHideMs > 0) {
          toastTimerRef.current = window.setTimeout(() => {
            toastTimerRef.current = null;
            setToast((prev) => (prev?.kind === "autoPrompt" ? null : prev));
          }, prompt.autoHideMs);
        }
      }),
    );

    track(
      onMicMeterLevel((payload) => {
        if (!active) return;
        setMicMeterRms(payload.micRms);
      }),
    );

    track(
      onTrayNavigate((payload) => {
        if (!active) return;
        if (
          payload.section === "live" ||
          payload.section === "history" ||
          payload.section === "knowledge" ||
          payload.section === "settings"
        ) {
          selectSection(payload.section);
        }
      }),
    );

    track(
      onTranscriptSegment((payload) => {
        if (!active) return;
        if (activeMeetingRef.current?.id === payload.meetingId) {
          setSegments((prev) =>
            prev.some((s) => s.id === payload.segment.id)
              ? prev.map((s) => (s.id === payload.segment.id ? payload.segment : s))
              : [...prev, payload.segment],
          );
        }
        if (payload.segment.isFinal) {
          setSelectedDetail((prev) => {
            if (!prev || prev.meeting.id !== payload.meetingId) return prev;
            const exists = prev.segments.some((s) => s.id === payload.segment.id);
            const nextSegments = exists
              ? prev.segments.map((s) => (s.id === payload.segment.id ? payload.segment : s))
              : [...prev.segments, payload.segment];
            return { ...prev, segments: nextSegments };
          });
        }
      }),
    );

    track(
      onSpeakersChanged((payload) => {
        if (!active) return;
        const labelMap = new Map(payload.speakers.map((s) => [s.speakerId, s.label]));
        if (activeMeetingRef.current?.id === payload.meetingId) {
          setActiveSpeakers(payload.speakers);
          setSegments((prev) =>
            prev.map((seg) =>
              seg.speaker === "remoteParticipants" && seg.speakerId && labelMap.has(seg.speakerId)
                ? { ...seg, speakerLabel: labelMap.get(seg.speakerId) ?? seg.speakerLabel }
                : seg,
            ),
          );
        }
        setSelectedDetail((prev) => {
          if (!prev || prev.meeting.id !== payload.meetingId) return prev;
          return {
            ...prev,
            speakers: payload.speakers,
            segments: prev.segments.map((seg) =>
              seg.speaker === "remoteParticipants" && seg.speakerId && labelMap.has(seg.speakerId)
                ? { ...seg, speakerLabel: labelMap.get(seg.speakerId) ?? seg.speakerLabel }
                : seg,
            ),
          };
        });
      }),
    );

    track(
      onMarkdownExported((payload) => {
        if (!active) return;
        setQueuedExportMeetingId((prev) => (prev === payload.meetingId ? null : prev));
        setToast({ kind: "saved", filename: payload.filename, path: payload.savedPath });
      }),
    );

    track(
      onNotesEnhanced((payload) => {
        if (!active || activeMeetingRef.current?.id !== payload.meetingId) return;
        setEnhanced((prev) => [...prev, payload.enhancedBlock]);
        setIsEnhancing(false);
      }),
    );

    track(
      onShorthandChanged((payload) => {
        if (!active || activeMeetingRef.current?.id !== payload.meetingId) return;
        if (payload.action === "upserted" && payload.block) {
          const incoming = payload.block;
          setShorthand((prev) => {
            const exists = prev.some((b) => b.id === incoming.id);
            const updated = exists
              ? prev.map((b) => (b.id === incoming.id ? incoming : b))
              : [...prev, incoming];
            return [...updated].sort(
              (a, b) => a.orderIndex - b.orderIndex || a.createdAtMs - b.createdAtMs,
            );
          });
        } else if (payload.action === "deleted") {
          setShorthand((prev) => prev.filter((b) => b.id !== payload.blockId));
        }
      }),
    );

    track(
      onAudioLevels((payload) => {
        if (!active || activeMeetingRef.current?.id !== payload.meetingId) return;
        setLevels({
          micRms: payload.micRms,
          systemRms: payload.systemRms,
          echoRisk: payload.echoRisk,
        });
      }),
    );

    track(
      onMeetingSummary((payload) => {
        if (!active) return;
        if (payload.status === "generating") {
          setSummarizingMeetingId(payload.meetingId);
          return;
        }
        setSummarizingMeetingId((prev) => (prev === payload.meetingId ? null : prev));
        if (payload.summary) {
          setMeetings((prev) =>
            prev.map((m) =>
              m.id === payload.meetingId ? { ...m, summary: payload.summary } : m,
            ),
          );
        }
        setSelectedDetail((prev) =>
          prev && prev.meeting.id === payload.meetingId
            ? {
                ...prev,
                meeting: { ...prev.meeting, summary: payload.summary ?? prev.meeting.summary },
              }
            : prev,
        );
      }),
    );

    track(
      onModelsStatus((status) => {
        if (!active) return;
        setRuntimeStatus(status);
      }),
    );

    track(
      onModelInstallProgress((progress) => {
        if (!active) return;
        setInstallProgress(progress);
      }),
    );

    track(
      onKbIndexProgress((progress) => {
        if (!active) return;
        setKbSources((prev) =>
          prev.map((src) =>
            src.id === progress.sourceId
              ? { ...src, status: progress.status, errorMessage: progress.errorMessage }
              : src,
          ),
        );
      }),
    );

    track(
      onContextCard((payload) => {
        if (!active || activeMeetingRef.current?.id !== payload.meetingId) return;
        setCards((prev) =>
          prev.some((c) => c.id === payload.card.id) ? prev : [payload.card, ...prev],
        );
      }),
    );

    track(
      onQaToken((payload) => {
        if (!active || activeQaRequestRef.current !== payload.requestId) return;
        setQaStreaming((prev) => prev + payload.delta);
      }),
    );

    track(
      onQaComplete((payload) => {
        if (!active || activeQaRequestRef.current !== payload.requestId) return;
        setQaAnswer({
          requestId: payload.requestId,
          answer: payload.answer,
          citations: payload.citations,
          grounded: payload.grounded,
        });
        setQaStreaming("");
        setQaLoading(false);
      }),
    );

    track(
      onQaError((payload) => {
        if (!active || activeQaRequestRef.current !== payload.requestId) return;
        setQaError(payload.error.message);
        setQaStreaming("");
        setQaLoading(false);
      }),
    );

    return () => {
      active = false;
      for (const fn of unlisteners) fn();
    };
  }, []);

  const handleStart = async (titleOverride?: string) => {
    setCaptureError(null);
    const current = activeMeetingRef.current;
    const isUnrecordedDraft = Boolean(
      current &&
        current.state === "stopped" &&
        current.segmentCount === 0 &&
        segments.length === 0,
    );
    const startTitle = titleOverride?.trim() || title;
    if (titleOverride?.trim()) {
      setTitle(titleOverride.trim());
    }
    preCallDraftLinesRef.current = shorthandRef.current.map((b) => b.text);
    try {
      const started = await startMeeting({
        title: startTitle,
        captureMode,
        resumeDraftMeetingId: isUnrecordedDraft && current ? current.id : undefined,
        triggerSource: "manual",
      });
      activeMeetingRef.current = started;
      setActiveMeeting(started);
      selectSection("live");
      clockRef.current = { baseElapsedMs: 0, startedWallMs: Date.now() };
      setElapsedMs(0);
      if (!isUnrecordedDraft) {
        shorthandRef.current = [];
        setShorthand([]);
        setEnhanced([]);
      }
      setSegments(await listTranscript(started.id));
      setCards(await listContextCards(started.id));
      setMeetings(await listMeetings());
    } catch (err) {
      setCaptureError(
        parseIpcError(
          err,
          "Unable to start recording. Check microphone and system audio permissions or switch audio source and try again.",
        ),
      );
    }
  };

  const runInlineSaveTransition = () => {
    if (saveTimerRef.current !== null) {
      window.clearTimeout(saveTimerRef.current);
      saveTimerRef.current = null;
    }
    if (prefersReducedMotion()) {
      setSaveFeedback("idle");
      return;
    }
    setSaveFeedback("saved");
    saveTimerRef.current = window.setTimeout(() => {
      saveTimerRef.current = null;
      setSaveFeedback("idle");
    }, 650);
  };

  const handlePause = async () => {
    const current = activeMeetingRef.current;
    if (!current || current.state !== "recording") return;
    try {
      const updated = await pauseMeeting(current.id);
      const base = updated.activeDurationMs ?? elapsedMs;
      clockRef.current = { baseElapsedMs: base, startedWallMs: Date.now() };
      setElapsedMs(base);
      activeMeetingRef.current = updated;
      setActiveMeeting(updated);
    } catch (err) {
      setCaptureError(parseIpcError(err, "Unable to pause recording."));
    }
  };

  const handleResume = async () => {
    const current = activeMeetingRef.current;
    if (!current || current.state !== "paused") return;
    try {
      const updated = await resumeMeeting(current.id);
      const base = updated.activeDurationMs ?? elapsedMs;
      clockRef.current = { baseElapsedMs: base, startedWallMs: Date.now() };
      setElapsedMs(base);
      activeMeetingRef.current = updated;
      setActiveMeeting(updated);
    } catch (err) {
      setCaptureError(parseIpcError(err, "Unable to resume recording."));
    }
  };

  const handleStop = async () => {
    if (!activeMeeting || saveFeedback !== "idle") return;
    setSaveFeedback("saving");
    try {
      await stopMeeting(activeMeeting.id);
      setMeetings(await listMeetings());
      resetMeetingSheet();
      runInlineSaveTransition();
    } catch (err) {
      setSaveFeedback("idle");
      setCaptureError(parseIpcError(err, "Unable to stop recording cleanly."));
    }
  };

  const handleDiscard = async (meetingIdOverride?: string) => {
    const targetId = meetingIdOverride ?? activeMeetingRef.current?.id;
    if (!targetId) return;
    const savedPreCallLines = [...preCallDraftLinesRef.current];
    const savedTitle = title;
    const res = await discardMeeting(targetId);
    setMeetings(await listMeetings());
    resetMeetingSheet();

    // Preserve pre-call Layer 0 user notes so discarding an accidental recording never loses drafts.
    if (savedPreCallLines.length > 0) {
      const draft = await createDraftMeeting(savedTitle);
      activeMeetingRef.current = draft;
      setActiveMeeting(draft);
      setTitle(draft.title);
      const restored: ShorthandBlock[] = [];
      for (let i = 0; i < savedPreCallLines.length; i += 1) {
        const text = savedPreCallLines[i];
        if (!text) continue;
        restored.push(
          await upsertShorthandBlock({ meetingId: draft.id, text, orderIndex: i }),
        );
      }
      shorthandRef.current = restored;
      setShorthand(restored);
      setMeetings(await listMeetings());
    }

    const message = res.suppressionNotice ?? "No audio saved · 5m cooldown for this app";
    showTransientNotice("Recording discarded", message, "coral", 4500);
  };

  const scheduleAutoEnhance = (meetingId: string) => {
    if (enhanceTimerRef.current !== null) {
      window.clearTimeout(enhanceTimerRef.current);
    }
    enhanceTimerRef.current = window.setTimeout(() => {
      enhanceTimerRef.current = null;
      setIsEnhancing(true);
      void enhanceNotesNow(meetingId).finally(() => setIsEnhancing(false));
    }, 1800);
  };

  const ensureDraftMeeting = async (): Promise<MeetingSummary> => {
    if (activeMeetingRef.current) return activeMeetingRef.current;
    if (!draftPromiseRef.current) {
      draftPromiseRef.current = createDraftMeeting(title)
        .then(async (created) => {
          activeMeetingRef.current = created;
          setActiveMeeting(created);
          setMeetings(await listMeetings());
          return created;
        })
        .finally(() => {
          draftPromiseRef.current = null;
        });
    }
    return draftPromiseRef.current;
  };

  const handleSyncShorthandLines = async (lines: string[]) => {
    const currentMeeting = activeMeetingRef.current;
    if (!currentMeeting && lines.length === 0) return;

    const targetMeeting = currentMeeting ?? (await ensureDraftMeeting());
    const existing = [...shorthandRef.current].sort(
      (a, b) => a.orderIndex - b.orderIndex || a.createdAtMs - b.createdAtMs,
    );

    const nextBlocks: ShorthandBlock[] = [];
    for (let i = 0; i < lines.length; i += 1) {
      const text = lines[i];
      if (!text) continue;
      const prev = existing[i];
      if (prev && prev.text === text && prev.orderIndex === i) {
        nextBlocks.push(prev);
        continue;
      }
      const saved = await upsertShorthandBlock({
        meetingId: targetMeeting.id,
        blockId: prev?.id,
        text,
        orderIndex: i,
      });
      nextBlocks.push(saved);
    }

    if (existing.length > lines.length) {
      for (let i = lines.length; i < existing.length; i += 1) {
        const extra = existing[i];
        if (extra) {
          await deleteShorthandBlock(targetMeeting.id, extra.id);
        }
      }
    }

    shorthandRef.current = nextBlocks;
    setShorthand(nextBlocks);
    if (nextBlocks.length > 0 && targetMeeting.state === "recording") {
      scheduleAutoEnhance(targetMeeting.id);
    }
  };

  const handleTitleBlur = async () => {
    const current = activeMeetingRef.current;
    const trimmed = title.trim();
    if (!current || !trimmed || trimmed === current.title) return;
    const updated = await renameMeeting(current.id, trimmed);
    setActiveMeeting((prev) =>
      prev && prev.id === current.id ? { ...prev, title: updated.title } : prev,
    );
    setMeetings(await listMeetings());
  };

  const handleUndoDeleteShorthand = async () => {
    if (!toast || toast.kind !== "undoBullet") return;
    const restore = toast.block;
    setToast(null);
    const saved = await upsertShorthandBlock({
      meetingId: restore.meetingId,
      blockId: restore.id,
      text: restore.text,
      orderIndex: restore.orderIndex,
    });
    setShorthand((prev) => {
      const next = prev.some((b) => b.id === saved.id) ? prev : [...prev, saved];
      return [...next].sort(
        (a, b) => a.orderIndex - b.orderIndex || a.createdAtMs - b.createdAtMs,
      );
    });
  };

  const handleExportMarkdown = async (meetingId?: string, skipSummaryWait = false) => {
    const targetId = meetingId ?? activeMeeting?.id;
    if (!targetId) return;
    try {
      const res = await saveNotesMarkdownFile(targetId, { skipSummaryWait });
      if (res.status === "queued") {
        setQueuedExportMeetingId(targetId);
        setToast({
          kind: "exportQueued",
          meetingId: targetId,
          filename: res.filename,
        });
      } else if (res.savedPath) {
        setQueuedExportMeetingId((prev) => (prev === targetId ? null : prev));
        setToast({ kind: "saved", filename: res.filename, path: res.savedPath });
      }
    } catch (err) {
      setCaptureError(
        parseIpcError(
          err,
          "Unable to export Markdown. Check disk space and folder permissions, then try again.",
        ),
      );
    }
  };

  const handleCancelQueuedExport = async (meetingId: string) => {
    await cancelQueuedMarkdownExport(meetingId);
    setQueuedExportMeetingId((prev) => (prev === meetingId ? null : prev));
    setToast((prev) =>
      prev?.kind === "exportQueued" && prev.meetingId === meetingId ? null : prev,
    );
  };

  const handleOpenLastMeeting = async (meetingId: string) => {
    selectSection("history");
    setSelectedDetail(await getMeetingDetail(meetingId));
  };

  const handleSelectMeeting = async (meetingId: string) => {
    setSelectedDetail(await getMeetingDetail(meetingId));
  };

  const handleRenameSpeaker = async (meetingId: string, speakerId: string, label: string) => {
    const updated = await renameMeetingSpeaker(meetingId, speakerId, label);
    const labelMap = new Map(updated.map((s) => [s.speakerId, s.label]));
    if (activeMeetingRef.current?.id === meetingId) {
      setActiveSpeakers(updated);
      setSegments((prev) =>
        prev.map((seg) =>
          seg.speaker === "remoteParticipants" && seg.speakerId && labelMap.has(seg.speakerId)
            ? { ...seg, speakerLabel: labelMap.get(seg.speakerId) ?? seg.speakerLabel }
            : seg,
        ),
      );
    }
    setSelectedDetail((prev) => {
      if (!prev || prev.meeting.id !== meetingId) return prev;
      return {
        ...prev,
        speakers: updated,
        segments: prev.segments.map((seg) =>
          seg.speaker === "remoteParticipants" && seg.speakerId && labelMap.has(seg.speakerId)
            ? { ...seg, speakerLabel: labelMap.get(seg.speakerId) ?? seg.speakerLabel }
            : seg,
        ),
      };
    });
  };

  const handleRenameMeeting = async (meetingId: string, newTitle: string) => {
    const updated = await renameMeeting(meetingId, newTitle);
    setMeetings(await listMeetings());
    if (selectedDetail?.meeting.id === meetingId) {
      setSelectedDetail(await getMeetingDetail(meetingId));
    }
    if (activeMeeting?.id === meetingId) {
      setTitle(updated.title);
      setActiveMeeting((prev) => (prev ? { ...prev, title: updated.title } : null));
    }
  };

  const handleDeleteMeeting = async (meetingId: string) => {
    await deleteMeeting(meetingId, true);
    if (selectedDetail?.meeting.id === meetingId) {
      setSelectedDetail(null);
    }
    if (activeMeeting?.id === meetingId) {
      resetMeetingSheet();
    }
    setMeetings(await listMeetings());
  };

  const handleDeleteAudio = async (meetingId: string) => {
    await deleteMeetingAudio(meetingId);
    setMeetings(await listMeetings());
    if (selectedDetail?.meeting.id === meetingId) {
      setSelectedDetail(await getMeetingDetail(meetingId));
    }
  };

  const handleOpenAudioFolder = async (meetingId: string) => {
    try {
      await openMeetingAudioFolder(meetingId);
    } catch (err) {
      setCaptureError(
        parseIpcError(
          err,
          "Unable to open the recordings folder. Check that the saved audio file still exists on disk.",
        ),
      );
    }
  };

  const handleAddKbSource = async (path: string, label?: string) => {
    setKbError(null);
    try {
      await addKbSource({ path, label });
      setKbSources(await listKbSources());
    } catch (err) {
      setKbError(
        formatIpcError(
          err,
          "Unable to link local source. Verify the path exists and is readable, then try again.",
        ),
      );
      setKbSources(await listKbSources());
    }
  };

  const handleReindexKbSource = async (sourceId: string) => {
    setKbError(null);
    try {
      await reindexKbSource(sourceId);
      setKbSources(await listKbSources());
    } catch (err) {
      setKbError(
        formatIpcError(
          err,
          "Unable to reindex this source. Confirm the file or folder still exists and try again.",
        ),
      );
    }
  };

  const handleRemoveKbSource = async (sourceId: string) => {
    setKbError(null);
    await removeKbSource(sourceId);
    setKbSources(await listKbSources());
  };

  const handleDismissCard = async (cardId: string) => {
    await dismissContextCard(cardId);
    setCards((prev) => prev.map((c) => (c.id === cardId ? { ...c, dismissed: true } : c)));
  };

  const handlePinCard = async (cardId: string, pinned: boolean) => {
    const updated = await pinContextCard(cardId, pinned);
    setCards((prev) =>
      prev
        .map((c) => (c.id === cardId ? (updated ?? { ...c, pinned }) : c))
        .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.createdAtMs - a.createdAtMs),
    );
  };

  const handleAskQa = async (question: string, scope: QaScope) => {
    const requestId = `qa-${Date.now()}`;
    activeQaRequestRef.current = requestId;
    setQaError(null);
    setQaStreaming("");
    setQaLoading(true);
    try {
      await askQa({
        requestId,
        meetingId: activeMeeting?.id,
        question,
        scope,
      });
    } catch (err) {
      if (activeQaRequestRef.current === requestId) {
        setQaError(
          formatIpcError(
            err,
            "Unable to answer right now. Verify a local model is ready in Settings and try again.",
          ),
        );
        setQaLoading(false);
      }
    }
  };

  const handleCancelQa = async () => {
    const requestId = activeQaRequestRef.current;
    if (!requestId) return;
    await cancelQa(requestId);
    setQaLoading(false);
    setQaStreaming("");
  };

  const handleUpdateSettings = async (patch: {
    retainAudioByDefault?: boolean;
    theme?: ThemePreference;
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
  }) => {
    setSettings(await updateSettings(patch));
  };

  const handleConnectMacosCalendar = async () => {
    const res = await requestMacosCalendarAccess();
    setMacosCalendarPerm(res.macosPermission);
    setNextCalendarEvent(res.nextEvent);
    setSettings(await getSettings());
  };

  const handleUnsuppressApp = async (appId: string) => {
    const status = await unsuppressAutoRecordApp(appId);
    setAutoRecordStatus(status);
    setSettings((prev) => ({ ...prev, suppressedApps: status.suppressedApps }));
  };

  const handleToggleAuto = () => {
    const next = !(settings.autoRecordEnabled ?? false);
    void handleUpdateSettings({ autoRecordEnabled: next });
  };

  const handleSelectProfile = async (profile: HardwareProfile) => {
    setInstallProgress(null);
    setSettings(await selectHardwareProfile(profile));
    setRuntimeStatus(await getModelsStatus());
    setProfilePacks(await getProfilePacks());
  };

  const handleSaveEndpoint = async (url: string | null) => {
    try {
      setSettings(await setLoopbackEndpoint(url));
      setRuntimeStatus(await getModelsStatus());
    } catch (err) {
      setInstallProgress({
        target: "endpoint",
        stage: "error",
        message: "",
        error: formatIpcError(
          err,
          "Unable to save endpoint. Enter a local loopback URL (127.0.0.1, ::1, or unix:///) and try again.",
        ),
      });
    }
  };

  const handleCancelInstall = async () => {
    await cancelModelInstall();
    setInstallProgress({
      target: `profile:${settings.activeProfile}`,
      stage: "cancelled",
      message: "Download paused. Click Install anytime to resume.",
      error: null,
    });
  };

  const handleInstallProfile = async (profile: HardwareProfile) => {
    setIsInstallingModel(true);
    setInstallProgress({
      target: `profile:${profile}`,
      stage: "starting",
      message: "Preparing local models…",
    });
    try {
      const res = await installProfileModels(profile);
      setInstallProgress({
        target: res.target,
        stage: "done",
        message: res.message,
        percent: 100,
      });
      await refreshModelState();
    } catch (err) {
      const info = parseIpcError(
        err,
        "Model installation failed. Check your connection and disk space, then click Install to resume.",
      );
      if (info.code === "CANCELLED" || info.message.includes("Download paused")) {
        setInstallProgress({
          target: `profile:${profile}`,
          stage: "cancelled",
          message: "Download paused. Click Install anytime to resume.",
          error: null,
        });
        await refreshModelState();
      } else {
        setInstallProgress({
          target: `profile:${profile}`,
          stage: "error",
          message: "",
          error: info.message,
        });
      }
    } finally {
      setIsInstallingModel(false);
    }
  };

  const handleImportModel = async () => {
    try {
      const res = await importLocalModelFile();
      if (res.imported) {
        await refreshModelState();
        setInstallProgress({
          target: "import",
          stage: "done",
          message: `Imported ${res.filename ?? "local model"}.`,
        });
      }
    } catch (err) {
      setInstallProgress({
        target: "import",
        stage: "error",
        message: "",
        error: formatIpcError(
          err,
          "Unable to import model file. Confirm the file is readable and in a supported format, then try again.",
        ),
      });
    }
  };

  startRef.current = () => {
    void handleStart();
  };
  stopRef.current = () => {
    void handleStop();
  };
  pauseToggleRef.current = () => {
    if (activeMeetingRef.current?.state === "paused") {
      void handleResume();
    } else if (activeMeetingRef.current?.state === "recording") {
      void handlePause();
    }
  };

  const isMac = isMacPlatform(probe?.os);
  const recordShortcutLabel = formatShortcutBadge("R", isMac);
  const pauseShortcutLabel = isMac ? "⌘⇧R" : "Ctrl+Shift+R";
  const settingsShortcutLabel = formatShortcutBadge(",", isMac);
  const isArmed = Boolean(settings.autoRecordEnabled || autoRecordStatus?.enabled);
  const lastMeeting =
    meetings.find(
      (m) =>
        m.state === "stopped" &&
        (m.segmentCount > 0 || m.shorthandCount > 0 || m.audioRetained || Boolean(m.summary)),
    ) ?? null;
  const showModelWarning = Boolean(
    runtimeStatus && (!runtimeStatus.sttReady || !runtimeStatus.llmReady),
  );
  const sheetStatusLabel = isPaused
    ? "Paused"
    : isRecording
      ? "Recording live"
      : isArmed
        ? "Watching for meetings"
        : "Ready";
  const graceRemainingSecs =
    autoRecordStatus?.phase === "endingGrace"
      ? autoRecordStatus.graceRemainingSecs
      : null;

  const visibleCards = cards.filter((c) => !c.dismissed && c.citations.length > 0);
  const rightRailContent =
    qaOpen || visibleCards.length > 0 ? (
      <div style={{ display: "grid", gap: "var(--space-4)" }}>
        {qaOpen && (
          <LiveQaPanel
            activeAnswer={qaAnswer}
            streamingText={qaStreaming}
            isLoading={qaLoading}
            errorMessage={qaError}
            onAsk={(q, sc) => void handleAskQa(q, sc)}
            onCancel={() => void handleCancelQa()}
            onClose={() => setQaOpen(false)}
          />
        )}
        <ContextCardPanel
          cards={visibleCards}
          onDismiss={(id) => void handleDismissCard(id)}
          onPin={(id, pinned) => void handlePinCard(id, pinned)}
        />
      </div>
    ) : null;

  return (
    <WorkspaceLayout
      activeSection={section}
      sidebarExpanded={sidebarExpanded}
      isRecording={isRecording}
      isPaused={isPaused}
      isArmed={isArmed}
      settingsShortcutLabel={settingsShortcutLabel}
      rightRailContent={rightRailContent}
      onSelectSection={selectSection}
      topBar={
        <MeetingHeaderControls
          title={title}
          activeSection={section}
          sidebarOpen={sidebarExpanded}
          isRecording={isRecording}
          isPaused={isPaused}
          isMac={isMac}
          elapsedMs={elapsedMs}
          showModelWarning={showModelWarning}
          lastMeeting={lastMeeting}
          nextEvent={nextCalendarEvent}
          onStop={() => void handleStop()}
          onToggleSidebar={() => setSidebarExpanded((v) => !v)}
          onOpenModelsSettings={() => selectSection("settings")}
          onOpenLastMeeting={(id) => void handleOpenLastMeeting(id)}
          onStartCalendarEvent={(ev) => void handleStart(ev.title)}
          onToggleQa={() => setQaOpen((v) => !v)}
        />
      }
      floatingOverlay={
        section === "live" ? (
          <PebbleDock
            isRecording={isRecording}
            isPaused={isPaused}
            isArmed={isArmed}
            saveFeedback={saveFeedback}
            elapsedMs={elapsedMs}
            segmentCount={segments.length}
            transcriptOpen={transcriptOpen}
            levels={levels}
            captureMode={captureMode}
            shortcutLabel={recordShortcutLabel}
            pauseShortcutLabel={pauseShortcutLabel}
            graceRemainingSecs={graceRemainingSecs}
            onStart={() => void handleStart()}
            onPause={() => void handlePause()}
            onResume={() => void handleResume()}
            onStop={() => void handleStop()}
            onDiscard={() => void handleDiscard()}
            onToggleAuto={handleToggleAuto}
            onToggleTranscript={() => setTranscriptOpen((v) => !v)}
            onCaptureModeChange={setCaptureMode}
            onKeepRecording={() => void keepAutoRecording().then(setAutoRecordStatus)}
            onStopNow={() => void stopAutoRecordingNow().then(() => void hydrateActiveMeeting())}
          />
        ) : null
      }
    >
      {captureError && (
        <div role="alert" className="khairn-alert-banner">
          <span style={{ minWidth: 0, flex: "1 1 14rem", overflowWrap: "break-word" }}>
            {captureError.message}
          </span>
          <div style={{ display: "flex", alignItems: "center", gap: "8px", flexShrink: 0 }}>
            {captureError.code === "MODEL_NOT_INSTALLED" && (
              <Button variant="default" onClick={() => selectSection("settings")}>
                Open Settings
              </Button>
            )}
            {captureError.retryable && (
              <Button variant="default" onClick={() => void handleStart()}>
                Try again
              </Button>
            )}
            <Button
              variant="quiet"
              aria-label="Dismiss error"
              style={{ minHeight: 28, padding: "2px 8px" }}
              onClick={() => setCaptureError(null)}
            >
              ×
            </Button>
          </div>
        </div>
      )}

      {section === "live" && (
        <HybridNotesCanvas
          title={title}
          shorthand={shorthand}
          enhanced={enhanced}
          isEnhancing={isEnhancing}
          metaDateLabel={formatMeetingDateTime(activeMeeting?.startedAtMs ?? Date.now())}
          statusLabel={sheetStatusLabel}
          onTitleChange={setTitle}
          onTitleBlur={() => void handleTitleBlur()}
          onSyncLines={(lines) => void handleSyncShorthandLines(lines)}
          footer={
            isActiveSession && transcriptOpen ? (
              <LiveTranscriptFooter
                segments={segments}
                levels={levels}
                isOpen={true}
                sttReady={runtimeStatus?.sttReady ?? true}
                calendarAttendees={activeCalendarAttendees}
                existingSpeakerLabels={activeSpeakers.map((s) => s.label)}
                onRenameSpeaker={
                  activeMeeting
                    ? (speakerId, nextLabel) =>
                        void handleRenameSpeaker(activeMeeting.id, speakerId, nextLabel)
                    : undefined
                }
                onToggle={() => setTranscriptOpen((v) => !v)}
                onOpenSettings={() => selectSection("settings")}
              />
            ) : null
          }
        />
      )}

      {section === "history" && (
        <MeetingHistoryView
          meetings={meetings}
          searchHits={searchHits}
          selectedDetail={selectedDetail}
          summarizingMeetingId={summarizingMeetingId}
          queuedExportMeetingId={queuedExportMeetingId}
          onSearch={(q) => void searchHistory(q).then(setSearchHits)}
          onSelectMeeting={(id) => void handleSelectMeeting(id)}
          onCloseDetail={() => setSelectedDetail(null)}
          onRenameMeeting={(id, nextTitle) => void handleRenameMeeting(id, nextTitle)}
          onRenameSpeaker={(id, speakerId, nextLabel) =>
            void handleRenameSpeaker(id, speakerId, nextLabel)
          }
          onDeleteMeeting={(id) => void handleDeleteMeeting(id)}
          onDeleteAudio={(id) => void handleDeleteAudio(id)}
          onOpenAudioFolder={(id) => void handleOpenAudioFolder(id)}
          onExportMarkdown={(id) => void handleExportMarkdown(id)}
          onExportWithoutSummary={(id) => void handleExportMarkdown(id, true)}
        />
      )}

      {section === "knowledge" && (
        <KnowledgeBaseView
          sources={kbSources}
          searchHits={kbHits}
          errorMessage={kbError}
          onAddSource={(path, label) => void handleAddKbSource(path, label)}
          onBrowsePath={async () => (await pickKbPath()).path}
          onReindexSource={(id) => void handleReindexKbSource(id)}
          onRemoveSource={(id) => void handleRemoveKbSource(id)}
          onSearch={(q) => void searchKb(q).then(setKbHits)}
        />
      )}

      {section === "settings" && (
        <SettingsView
          settings={settings}
          probe={probe}
          runtimeStatus={runtimeStatus}
          installedModels={installedModels}
          profilePacks={profilePacks}
          installProgress={installProgress}
          isInstallingModel={isInstallingModel}
          micMeterRms={isRecording ? levels.micRms : micMeterRms}
          macosCalendarPermission={macosCalendarPerm}
          onUpdateSettings={(patch) => void handleUpdateSettings(patch)}
          onConnectMacosCalendar={() => void handleConnectMacosCalendar()}
          onPickCalendarIcs={async () => (await pickCalendarIcsPath()).path}
          onValidateCalendarSource={(kind, pathOrUrl) => validateCalendarSource(kind, pathOrUrl)}
          onUnsuppressApp={(appId) => void handleUnsuppressApp(appId)}
          onSelectProfile={(p) => void handleSelectProfile(p)}
          onInstallProfile={(p) => void handleInstallProfile(p)}
          onCancelInstall={() => void handleCancelInstall()}
          onSaveEndpoint={(url) => void handleSaveEndpoint(url)}
          onImportModel={() => void handleImportModel()}
          onOpenModelsFolder={() => void openModelsFolder()}
        />
      )}

      <div className="khairn-toast-region" role="status" aria-live="polite">
        {toast?.kind === "autoPrompt" && (
          <div className="khairn-os-toast" role="alert">
            <div className="khairn-toast-top">
              <div className="khairn-toast-title">
                <span
                  className={`khairn-led-dot${toast.prompt.kind === "autoStarted" ? " coral" : ""}`}
                  aria-hidden="true"
                />
                <span>
                  {toast.prompt.kind === "autoStarted"
                    ? `Recording · ${toast.prompt.appLabel}`
                    : `${toast.prompt.appLabel} detected`}
                </span>
              </div>
              <button
                type="button"
                className="khairn-icon-btn"
                aria-label="Dismiss notification"
                onClick={() => setToast(null)}
              >
                ×
              </button>
            </div>
            <div className="khairn-toast-sub">{toast.prompt.message}</div>
            <div className="khairn-toast-actions">
              {toast.prompt.kind === "ask" ? (
                <>
                  <button
                    type="button"
                    className="khairn-toast-btn primary"
                    onClick={() => {
                      setToast(null);
                      void acceptAutoRecordPrompt().then(() => void hydrateActiveMeeting());
                    }}
                  >
                    Record
                  </button>
                  <button
                    type="button"
                    className="khairn-toast-btn"
                    onClick={() => {
                      setToast(null);
                      void ignoreAutoRecordPrompt().then(setAutoRecordStatus);
                    }}
                  >
                    Ignore
                  </button>
                </>
              ) : (
                <>
                  <button
                    type="button"
                    className="khairn-toast-btn"
                    onClick={() => {
                      setToast(null);
                      selectSection("live");
                    }}
                  >
                    Open notes
                  </button>
                  {toast.prompt.meetingId && (
                    <button
                      type="button"
                      className="khairn-toast-btn danger"
                      onClick={() => {
                        const targetId = toast.prompt.meetingId;
                        setToast(null);
                        if (targetId) void handleDiscard(targetId);
                      }}
                    >
                      Discard
                    </button>
                  )}
                </>
              )}
            </div>
          </div>
        )}

        {toast?.kind === "notice" && (
          <div className="khairn-os-toast">
            <div className="khairn-toast-top">
              <div className="khairn-toast-title">
                <span
                  className={`khairn-led-dot${toast.tone === "coral" ? " coral" : ""}`}
                  aria-hidden="true"
                />
                <span>{toast.title}</span>
              </div>
              <button
                type="button"
                className="khairn-icon-btn"
                aria-label="Dismiss notification"
                onClick={() => setToast(null)}
              >
                ×
              </button>
            </div>
            <div className="khairn-toast-sub">{toast.message}</div>
          </div>
        )}

        {toast?.kind === "exportQueued" && (
          <div className="khairn-os-toast">
            <div className="khairn-toast-sub">
              Exporting {toast.filename} once summary finishes…
            </div>
            <div className="khairn-toast-actions">
              <button
                type="button"
                className="khairn-toast-btn"
                onClick={() => void handleExportMarkdown(toast.meetingId, true)}
              >
                Export now
              </button>
              <button
                type="button"
                className="khairn-toast-btn"
                onClick={() => void handleCancelQueuedExport(toast.meetingId)}
              >
                Cancel
              </button>
            </div>
          </div>
        )}

        {toast?.kind === "saved" && (
          <div className="khairn-os-toast">
            <div className="khairn-toast-top">
              <div className="khairn-toast-title">
                <span className="khairn-led-dot" aria-hidden="true" />
                <span>Saved {toast.filename}</span>
              </div>
              <button
                type="button"
                className="khairn-icon-btn"
                aria-label="Dismiss notification"
                onClick={() => setToast(null)}
              >
                ×
              </button>
            </div>
            <div className="khairn-toast-actions">
              <button
                type="button"
                className="khairn-toast-btn"
                onClick={() => void revealSavedMarkdownFile(toast.path)}
              >
                Reveal in folder
              </button>
            </div>
          </div>
        )}

        {toast?.kind === "undoBullet" && (
          <div className="khairn-os-toast">
            <div className="khairn-toast-sub">Bullet removed</div>
            <div className="khairn-toast-actions">
              <button
                type="button"
                className="khairn-toast-btn"
                onClick={() => void handleUndoDeleteShorthand()}
              >
                Undo
              </button>
              <button
                type="button"
                className="khairn-toast-btn"
                onClick={() => setToast(null)}
              >
                Dismiss
              </button>
            </div>
          </div>
        )}
      </div>
    </WorkspaceLayout>
  );
}
