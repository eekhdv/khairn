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
  onTranscriptSegment,
  openMeetingAudioFolder,
  openModelsFolder,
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
  const [captureError, setCaptureError] = useState<string | null>(null);
  const [activeMeeting, setActiveMeeting] = useState<MeetingSummary | null>(null);
  const activeMeetingRef = useRef<MeetingSummary | null>(null);
  const [pendingSaveMeeting, setPendingSaveMeeting] = useState<MeetingSummary | null>(null);
  const [savedToast, setSavedToast] = useState<{ filename: string; path: string } | null>(null);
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
  });
  const [probe, setProbe] = useState<HardwareProfileProbe | null>(null);
  const [runtimeStatus, setRuntimeStatus] = useState<RuntimeStatus | null>(null);
  const [installedModels, setInstalledModels] = useState<InstalledModel[]>([]);
  const [profilePacks, setProfilePacks] = useState<ProfilePackStatus[]>([]);
  const [installProgress, setInstallProgress] = useState<ModelInstallProgress | null>(null);
  const [isInstallingModel, setIsInstallingModel] = useState(false);
  const enhanceTimerRef = useRef<number | null>(null);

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
    document.documentElement.dataset.theme = settings.theme;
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
    setShorthand([]);
    setEnhanced([]);
    setMeetingSummary(null);
    setIsSummarizing(false);
    setSegments([]);
    setCards([]);
    setElapsedMs(0);
    try {
      const created = await startMeeting({ title, captureMode });
      activeMeetingRef.current = created;
      setActiveMeeting(created);
      setSection("live");
      setSegments(await listTranscript(created.id));
      setCards(await listContextCards(created.id));
      setMeetings(await listMeetings());
    } catch (err) {
      setCaptureError(formatIpcError(err, "Could not start recording."));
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
    setActiveMeeting((prev) => (prev && prev.id === targetId ? { ...prev, title: updated.title } : prev));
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
    setShorthand((prev) => [...prev, block]);
    scheduleAutoEnhance(targetMeeting.id);
  };

  const handleDeleteShorthand = async (blockId: string) => {
    if (!activeMeeting) return;
    await deleteShorthandBlock(activeMeeting.id, blockId);
    setShorthand((prev) => prev.filter((b) => b.id !== blockId));
  };

  const handleEnhanceNow = async () => {
    if (!activeMeeting) return;
    setIsEnhancing(true);
    try {
      await enhanceNotesNow(activeMeeting.id);
    } finally {
      setIsEnhancing(false);
    }
  };

  const handleExportMarkdown = async (meetingId?: string) => {
    const targetId = meetingId ?? activeMeeting?.id;
    if (!targetId) return;
    try {
      const res = await saveNotesMarkdownFile(targetId);
      setSavedToast({ filename: res.filename, path: res.savedPath });
    } catch (err) {
      setCaptureError(formatIpcError(err, "Could not export markdown file."));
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
      setCaptureError(formatIpcError(err, "Could not open audio folder."));
    }
  };

  const handleAddKbSource = async (path: string, label?: string) => {
    setKbError(null);
    try {
      await addKbSource({ path, label });
      setKbSources(await listKbSources());
    } catch (err) {
      setKbError(formatIpcError(err, "Failed to link local source."));
      setKbSources(await listKbSources());
    }
  };

  const handleReindexKbSource = async (sourceId: string) => {
    setKbError(null);
    try {
      await reindexKbSource(sourceId);
      setKbSources(await listKbSources());
    } catch (err) {
      setKbError(formatIpcError(err, "Failed to reindex local source."));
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
        setQaError(formatIpcError(err, "Q&A request failed."));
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
        error: formatIpcError(err, "Could not save endpoint."),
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
      message: "Preparing local models...",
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
      const code =
        typeof err === "object" && err !== null && "code" in err
          ? (err as { code?: unknown }).code
          : undefined;
      const msg = formatIpcError(err, "Model installation failed.");
      if (code === "CANCELLED" || msg.includes("Download paused")) {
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
          error: msg,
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
        error: formatIpcError(err, "Could not import model file."),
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
        <div
          role="alert"
          style={{
            maxWidth: "68ch",
            margin: "var(--space-3) auto 0",
            padding: "var(--space-2) var(--space-3)",
            fontSize: 13,
            color: "var(--ink-secondary)",
            border: "1px solid var(--border-hairline)",
            borderRadius: "var(--radius-md)",
          }}
        >
          {captureError}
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

      {savedToast && (
        <div className="khairn-toast" role="status">
          <span>Saved {savedToast.filename}</span>
          <Button
            variant="quiet"
            style={{ minHeight: 28, padding: "2px 8px" }}
            onClick={() => void revealSavedMarkdownFile(savedToast.path)}
          >
            Show in Finder
          </Button>
          <Button
            variant="quiet"
            aria-label="Dismiss notification"
            style={{ minHeight: 28, padding: "2px 8px" }}
            onClick={() => setSavedToast(null)}
          >
            ×
          </Button>
        </div>
      )}
    </WorkspaceLayout>
  );
}
