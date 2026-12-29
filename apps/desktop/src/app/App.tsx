import { useEffect, useRef, useState } from "react";
import { ContextCardPanel } from "@/features/context-cards";
import { HybridNotesCanvas } from "@/features/hybrid-notes";
import { KnowledgeBaseView } from "@/features/knowledge-base";
import { LiveQaPanel } from "@/features/live-qa";
import { MeetingHistoryView } from "@/features/meeting-history";
import {
  MeetingHeaderControls,
  SaveMeetingModal,
  TranscriptBar,
} from "@/features/meeting-live";
import { SettingsView } from "@/features/models-settings";
import {
  addKbSource,
  askQa,
  cancelModelInstall,
  cancelQa,
  createDraftMeeting,
  deleteMeeting,
  deleteMeetingAudio,
  deleteShorthandBlock,
  dismissContextCard,
  enhanceNotesNow,
  formatIpcError,
  getHardwareProbe,
  getMeetingDetail,
  getModelsStatus,
  getProfilePacks,
  getSettings,
  importLocalModelFile,
  installProfileModels,
  listContextCards,
  listInstalledModels,
  listKbSources,
  listMeetings,
  listTranscript,
  onAudioLevels,
  onContextCard,
  onKbIndexProgress,
  onMeetingSummary,
  onModelInstallProgress,
  onModelsStatus,
  onNotesEnhanced,
  onQaComplete,
  onQaError,
  onQaToken,
  onShorthandChanged,
  onTranscriptSegment,
  openMeetingAudioFolder,
  openModelsFolder,
  parseIpcError,
  pickKbPath,
  pinContextCard,
  reindexKbSource,
  removeKbSource,
  renameMeeting,
  revealSavedMarkdownFile,
  saveNotesMarkdownFile,
  searchHistory,
  searchKb,
  selectHardwareProfile,
  setLoopbackEndpoint,
  startMeeting,
  stopMeeting,
  updateSettings,
  upsertShorthandBlock,
} from "@/shared/api";
import type {
  AudioLevels,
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
} from "@/shared/api/types";
import { formatDefaultMeetingTitle } from "@/shared/lib/format-timestamp";
import { Button } from "@/shared/ui/Button";
import { WorkspaceLayout, type NavSection } from "./WorkspaceLayout";

type ToastState =
  | { kind: "saved"; filename: string; path: string }
  | { kind: "undoBullet"; block: ShorthandBlock };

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

export function App() {
  const [section, setSection] = useState<NavSection>("live");
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [transcriptOpen, setTranscriptOpen] = useState(false);
  const [qaOpen, setQaOpen] = useState(false);

  const [title, setTitle] = useState("Untitled Meeting");
  const [captureMode, setCaptureMode] = useState<CaptureMode>(() =>
    typeof window !== "undefined" && "__TAURI_INTERNALS__" in window ? "dual" : "replay",
  );
  const [captureError, setCaptureError] = useState<IpcErrorInfo | null>(null);
  const [activeMeeting, setActiveMeeting] = useState<MeetingSummary | null>(null);
  const activeMeetingRef = useRef<MeetingSummary | null>(null);
  const [pendingSaveMeeting, setPendingSaveMeeting] = useState<MeetingSummary | null>(null);
  const [toast, setToast] = useState<ToastState | null>(null);
  const [elapsedMs, setElapsedMs] = useState(0);
  const [segments, setSegments] = useState<TranscriptSegment[]>([]);
  const [levels, setLevels] = useState<AudioLevels>({
    micRms: 0,
    systemRms: 0,
    echoRisk: false,
  });

  const [shorthand, setShorthand] = useState<ShorthandBlock[]>([]);
  const [enhanced, setEnhanced] = useState<EnhancedBlock[]>([]);
  const [meetingSummary, setMeetingSummary] = useState<string | null>(null);
  const [isSummarizing, setIsSummarizing] = useState(false);
  const [summarizingMeetingId, setSummarizingMeetingId] = useState<string | null>(null);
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
  });
  const [probe, setProbe] = useState<HardwareProfileProbe | null>(null);
  const [runtimeStatus, setRuntimeStatus] = useState<RuntimeStatus | null>(null);
  const [installedModels, setInstalledModels] = useState<InstalledModel[]>([]);
  const [profilePacks, setProfilePacks] = useState<ProfilePackStatus[]>([]);
  const [installProgress, setInstallProgress] = useState<ModelInstallProgress | null>(null);
  const [isInstallingModel, setIsInstallingModel] = useState(false);
  const enhanceTimerRef = useRef<number | null>(null);
  const themeInitializedRef = useRef(false);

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

  useEffect(() => {
    activeMeetingRef.current = activeMeeting;
  }, [activeMeeting]);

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
      if (enhanceTimerRef.current !== null) {
        window.clearTimeout(enhanceTimerRef.current);
      }
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey)) return;
      if (event.key === "\\") {
        event.preventDefault();
        setSidebarOpen((v) => !v);
      } else if (event.key === ",") {
        event.preventDefault();
        setSettingsOpen((v) => !v);
      } else if (event.key.toLowerCase() === "t") {
        event.preventDefault();
        setTranscriptOpen((v) => !v);
      } else if (event.key.toLowerCase() === "k") {
        event.preventDefault();
        setQaOpen((v) => !v);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    if (!activeMeeting || activeMeeting.state !== "recording") return;
    const timer = window.setInterval(() => {
      setElapsedMs(Date.now() - activeMeeting.startedAtMs);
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
      onTranscriptSegment((payload) => {
        if (!active || activeMeetingRef.current?.id !== payload.meetingId) return;
        setSegments((prev) =>
          prev.some((s) => s.id === payload.segment.id)
            ? prev.map((s) => (s.id === payload.segment.id ? payload.segment : s))
            : [...prev, payload.segment],
        );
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
          if (activeMeetingRef.current?.id === payload.meetingId) {
            setIsSummarizing(true);
          }
          return;
        }
        setSummarizingMeetingId((prev) => (prev === payload.meetingId ? null : prev));
        if (activeMeetingRef.current?.id === payload.meetingId) {
          setIsSummarizing(false);
          if (payload.summary) {
            setMeetingSummary(payload.summary);
          }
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

  const handleOpenSettings = () => {
    setSettingsOpen(true);
    void refreshModelState();
  };

  const handleStart = async () => {
    setCaptureError(null);
    const current = activeMeetingRef.current;
    const isUnrecordedDraft = Boolean(
      current &&
        current.state === "stopped" &&
        current.segmentCount === 0 &&
        segments.length === 0,
    );
    try {
      const started = await startMeeting({
        title,
        captureMode,
        resumeDraftMeetingId: isUnrecordedDraft && current ? current.id : undefined,
      });
      activeMeetingRef.current = started;
      setActiveMeeting(started);
      setSection("live");
      setElapsedMs(0);
      setMeetingSummary(null);
      setIsSummarizing(false);
      if (!isUnrecordedDraft) {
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
          "Unable to start recording. Check microphone and system audio permissions or switch Capture mode and try again.",
        ),
      );
    }
  };

  const handleStop = async () => {
    if (!activeMeeting) return;
    const stopped = await stopMeeting(activeMeeting.id);
    activeMeetingRef.current = stopped;
    setActiveMeeting(stopped);
    setMeetings(await listMeetings());
    setPendingSaveMeeting(stopped);
  };

  const handleCommitStopTitle = async (chosenTitle: string) => {
    if (!pendingSaveMeeting) return;
    const targetId = pendingSaveMeeting.id;
    setPendingSaveMeeting(null);
    const updated = await renameMeeting(targetId, chosenTitle);
    setTitle(updated.title);
    setActiveMeeting((prev) =>
      prev && prev.id === targetId ? { ...prev, title: updated.title } : prev,
    );
    setMeetings(await listMeetings());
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

  const handleAddShorthand = async (text: string) => {
    let targetMeeting = activeMeeting;
    if (!targetMeeting) {
      targetMeeting = await createDraftMeeting(title);
      activeMeetingRef.current = targetMeeting;
      setActiveMeeting(targetMeeting);
      setMeetings(await listMeetings());
    }
    const block = await upsertShorthandBlock({
      meetingId: targetMeeting.id,
      text,
      orderIndex: shorthand.length,
    });
    setShorthand((prev) => (prev.some((b) => b.id === block.id) ? prev : [...prev, block]));
    scheduleAutoEnhance(targetMeeting.id);
  };

  const handleDeleteShorthand = async (blockId: string) => {
    if (!activeMeeting) return;
    const snapshot = shorthand.find((b) => b.id === blockId) ?? null;
    await deleteShorthandBlock(activeMeeting.id, blockId);
    setShorthand((prev) => prev.filter((b) => b.id !== blockId));
    if (snapshot) {
      setToast({ kind: "undoBullet", block: snapshot });
    }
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

  const handleEnhanceNow = async () => {
    if (!activeMeeting) return;
    setIsEnhancing(true);
    try {
      await enhanceNotesNow(activeMeeting.id);
    } catch (err) {
      setCaptureError(
        parseIpcError(
          err,
          "Unable to enhance notes right now. Verify your local model is ready in Settings and try again.",
        ),
      );
    } finally {
      setIsEnhancing(false);
    }
  };

  const handleExportMarkdown = async (meetingId?: string) => {
    const targetId = meetingId ?? activeMeeting?.id;
    if (!targetId) return;
    try {
      const res = await saveNotesMarkdownFile(targetId);
      setToast({ kind: "saved", filename: res.filename, path: res.savedPath });
    } catch (err) {
      setCaptureError(
        parseIpcError(
          err,
          "Unable to export Markdown. Check disk space and folder permissions, then try again.",
        ),
      );
    }
  };

  const handleSelectMeeting = async (meetingId: string) => {
    setSelectedDetail(await getMeetingDetail(meetingId));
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
      activeMeetingRef.current = null;
      setActiveMeeting(null);
      setShorthand([]);
      setEnhanced([]);
      setSegments([]);
      setCards([]);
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
  }) => {
    setSettings(await updateSettings(patch));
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

  const isRecording = activeMeeting?.state === "recording";
  const showModelWarning = Boolean(
    runtimeStatus && (!runtimeStatus.sttReady || !runtimeStatus.llmReady),
  );
  const defaultStopTitle = pendingSaveMeeting
    ? pendingSaveMeeting.title && pendingSaveMeeting.title !== "Untitled Meeting"
      ? pendingSaveMeeting.title
      : formatDefaultMeetingTitle(pendingSaveMeeting.startedAtMs)
    : "";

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
      sidebarOpen={sidebarOpen}
      settingsOpen={settingsOpen}
      rightRailContent={rightRailContent}
      onSelectSection={setSection}
      onOpenSettings={handleOpenSettings}
      topBar={
        <MeetingHeaderControls
          title={title}
          activeSection={section}
          sidebarOpen={sidebarOpen}
          isRecording={isRecording}
          elapsedMs={elapsedMs}
          captureMode={captureMode}
          showModelWarning={showModelWarning}
          onCaptureModeChange={setCaptureMode}
          onTitleChange={setTitle}
          onStart={() => void handleStart()}
          onStop={() => void handleStop()}
          onToggleSidebar={() => setSidebarOpen((v) => !v)}
          onOpenModelsSettings={handleOpenSettings}
          onToggleQa={() => setQaOpen((v) => !v)}
        />
      }
      bottomBar={
        section === "live" || isRecording ? (
          <TranscriptBar
            segments={segments}
            levels={levels}
            isOpen={transcriptOpen}
            sttReady={runtimeStatus?.sttReady ?? true}
            isRecording={isRecording}
            onToggle={() => setTranscriptOpen((v) => !v)}
            onOpenSettings={handleOpenSettings}
          />
        ) : null
      }
    >
      {captureError && (
        <div role="alert" className="khairn-alert-banner">
          <span style={{ minWidth: 0, flex: "1 1 14rem", overflowWrap: "break-word" }}>
            {captureError.message}
          </span>
          <div style={{ display: "flex", alignItems: "center", gap: "var(--space-2)", flexShrink: 0 }}>
            {captureError.code === "MODEL_NOT_INSTALLED" && (
              <Button variant="default" onClick={handleOpenSettings}>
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
          shorthand={shorthand}
          enhanced={enhanced}
          summary={meetingSummary}
          isSummarizing={isSummarizing}
          isEnhancing={isEnhancing}
          onAddShorthand={(text) => void handleAddShorthand(text)}
          onDeleteShorthand={(id) => void handleDeleteShorthand(id)}
          onEnhanceNow={() => void handleEnhanceNow()}
          onExportMarkdown={() => void handleExportMarkdown()}
        />
      )}
      {section === "history" && (
        <MeetingHistoryView
          meetings={meetings}
          searchHits={searchHits}
          selectedDetail={selectedDetail}
          summarizingMeetingId={summarizingMeetingId}
          onSearch={(q) => void searchHistory(q).then(setSearchHits)}
          onSelectMeeting={(id) => void handleSelectMeeting(id)}
          onCloseDetail={() => setSelectedDetail(null)}
          onRenameMeeting={(id, nextTitle) => void handleRenameMeeting(id, nextTitle)}
          onDeleteMeeting={(id) => void handleDeleteMeeting(id)}
          onDeleteAudio={(id) => void handleDeleteAudio(id)}
          onOpenAudioFolder={(id) => void handleOpenAudioFolder(id)}
          onExportMarkdown={(id) => void handleExportMarkdown(id)}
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

      {settingsOpen && (
        <SettingsView
          settings={settings}
          probe={probe}
          runtimeStatus={runtimeStatus}
          installedModels={installedModels}
          profilePacks={profilePacks}
          installProgress={installProgress}
          isInstallingModel={isInstallingModel}
          onUpdateSettings={(patch) => void handleUpdateSettings(patch)}
          onSelectProfile={(p) => void handleSelectProfile(p)}
          onInstallProfile={(p) => void handleInstallProfile(p)}
          onCancelInstall={() => void handleCancelInstall()}
          onSaveEndpoint={(url) => void handleSaveEndpoint(url)}
          onImportModel={() => void handleImportModel()}
          onOpenModelsFolder={() => void openModelsFolder()}
          onClose={() => setSettingsOpen(false)}
        />
      )}

      {pendingSaveMeeting && (
        <SaveMeetingModal
          defaultTitle={defaultStopTitle}
          onSave={(chosen) => void handleCommitStopTitle(chosen)}
          onSkip={() =>
            void handleCommitStopTitle(formatDefaultMeetingTitle(pendingSaveMeeting.startedAtMs))
          }
        />
      )}

      <div className="khairn-toast-region" role="status" aria-live="polite">
        {toast?.kind === "saved" && (
          <div className="khairn-toast">
            <span>Saved {toast.filename}</span>
            <Button
              variant="quiet"
              style={{ minHeight: 28, padding: "2px 8px" }}
              onClick={() => void revealSavedMarkdownFile(toast.path)}
            >
              Reveal in folder
            </Button>
            <Button
              variant="quiet"
              aria-label="Dismiss notification"
              style={{ minHeight: 28, padding: "2px 8px" }}
              onClick={() => setToast(null)}
            >
              ×
            </Button>
          </div>
        )}
        {toast?.kind === "undoBullet" && (
          <div className="khairn-toast">
            <span>Bullet removed</span>
            <Button
              variant="quiet"
              style={{ minHeight: 28, padding: "2px 8px" }}
              onClick={() => void handleUndoDeleteShorthand()}
            >
              Undo
            </Button>
            <Button
              variant="quiet"
              aria-label="Dismiss notification"
              style={{ minHeight: 28, padding: "2px 8px" }}
              onClick={() => setToast(null)}
            >
              ×
            </Button>
          </div>
        )}
      </div>
    </WorkspaceLayout>
  );
}
