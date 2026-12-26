import { useEffect, useRef, useState } from "react";
import { ContextCardPanel } from "@/features/context-cards";
import { HybridNotesCanvas } from "@/features/hybrid-notes";
import { KnowledgeBaseView } from "@/features/knowledge-base";
import { LiveQaPanel } from "@/features/live-qa";
import { MeetingHistoryView } from "@/features/meeting-history";
import { MeetingHeaderControls, TranscriptBar } from "@/features/meeting-live";
import { SettingsView } from "@/features/models-settings";
import {
  deleteMeetingAudio,
  deleteShorthandBlock,
  enhanceNotesNow,
  exportNotesMarkdown,
  getHardwareProbe,
  getMeetingDetail,
  getModelsStatus,
  getSettings,
  listMeetings,
  listTranscript,
  onAudioLevels,
  onModelsStatus,
  onNotesEnhanced,
  onTranscriptSegment,
  searchHistory,
  selectHardwareProfile,
  setLoopbackEndpoint,
  startMeeting,
  stopMeeting,
  updateSettings,
  upsertShorthandBlock,
} from "@/shared/api";
import type {
  AudioLevels,
  ContextCard,
  EnhancedBlock,
  HardwareProfile,
  HardwareProfileProbe,
  MeetingDetailPayload,
  MeetingSearchHit,
  MeetingSummary,
  RuntimeStatus,
  ShorthandBlock,
  ThemePreference,
  TranscriptSegment,
  UserSettings,
} from "@/shared/api/types";
import { WorkspaceLayout, type NavSection } from "./WorkspaceLayout";

export function App() {
  const [section, setSection] = useState<NavSection>("live");
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [transcriptOpen, setTranscriptOpen] = useState(false);
  const [qaOpen, setQaOpen] = useState(false);

  const [title, setTitle] = useState("Untitled Meeting");
  const [activeMeeting, setActiveMeeting] = useState<MeetingSummary | null>(null);
  const [elapsedMs, setElapsedMs] = useState(0);
  const [segments, setSegments] = useState<TranscriptSegment[]>([]);
  const [levels, setLevels] = useState<AudioLevels>({
    micRms: 0,
    systemRms: 0,
    echoRisk: false,
  });

  const [shorthand, setShorthand] = useState<ShorthandBlock[]>([]);
  const [enhanced, setEnhanced] = useState<EnhancedBlock[]>([]);
  const [isEnhancing, setIsEnhancing] = useState(false);
  const [cards, setCards] = useState<ContextCard[]>([]);
  const [meetings, setMeetings] = useState<MeetingSummary[]>([]);
  const [searchHits, setSearchHits] = useState<MeetingSearchHit[]>([]);
  const [selectedDetail, setSelectedDetail] = useState<MeetingDetailPayload | null>(null);

  const [settings, setSettings] = useState<UserSettings>({
    retainAudioByDefault: true,
    theme: "system",
    activeProfile: "balanced",
    loopbackEndpoint: null,
  });
  const [probe, setProbe] = useState<HardwareProfileProbe | null>(null);
  const [runtimeStatus, setRuntimeStatus] = useState<RuntimeStatus | null>(null);
  const enhanceTimerRef = useRef<number | null>(null);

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
    void listMeetings().then((list) => {
      if (active) setMeetings(list);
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
    let unlistenTranscript: (() => void) | undefined;
    let unlistenNotes: (() => void) | undefined;
    let unlistenLevels: (() => void) | undefined;
    let unlistenModels: (() => void) | undefined;

    void onTranscriptSegment((payload) => {
      if (!active) return;
      setSegments((prev) =>
        prev.some((s) => s.id === payload.segment.id)
          ? prev.map((s) => (s.id === payload.segment.id ? payload.segment : s))
          : [...prev, payload.segment],
      );
    }).then((fn) => {
      if (active) unlistenTranscript = fn;
      else fn();
    });

    void onNotesEnhanced((payload) => {
      if (!active) return;
      setEnhanced((prev) => [...prev, payload.enhancedBlock]);
      setIsEnhancing(false);
    }).then((fn) => {
      if (active) unlistenNotes = fn;
      else fn();
    });

    void onAudioLevels((payload) => {
      if (!active) return;
      setLevels({
        micRms: payload.micRms,
        systemRms: payload.systemRms,
        echoRisk: payload.echoRisk,
      });
    }).then((fn) => {
      if (active) unlistenLevels = fn;
      else fn();
    });

    void onModelsStatus((status) => {
      if (!active) return;
      setRuntimeStatus(status);
    }).then((fn) => {
      if (active) unlistenModels = fn;
      else fn();
    });

    return () => {
      active = false;
      unlistenTranscript?.();
      unlistenNotes?.();
      unlistenLevels?.();
      unlistenModels?.();
    };
  }, []);

  const handleStart = async () => {
    const created = await startMeeting({ title, captureMode: "replay" });
    setActiveMeeting(created);
    setElapsedMs(0);
    setSegments(await listTranscript(created.id));
    setMeetings(await listMeetings());
  };

  const handleStop = async () => {
    if (!activeMeeting) return;
    const stopped = await stopMeeting(activeMeeting.id);
    setActiveMeeting(stopped);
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
    const meetingId = activeMeeting?.id ?? (await startMeeting({ title, captureMode: "replay" })).id;
    if (!activeMeeting) {
      const list = await listMeetings();
      setMeetings(list);
      const created = list.find((m) => m.id === meetingId) ?? null;
      setActiveMeeting(created);
    }
    const block = await upsertShorthandBlock({
      meetingId,
      text,
      orderIndex: shorthand.length,
    });
    setShorthand((prev) => [...prev, block]);
    scheduleAutoEnhance(meetingId);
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
    await exportNotesMarkdown(targetId);
  };

  const handleSelectMeeting = async (meetingId: string) => {
    setSelectedDetail(await getMeetingDetail(meetingId));
  };

  const handleDeleteAudio = async (meetingId: string) => {
    await deleteMeetingAudio(meetingId);
    setMeetings(await listMeetings());
    if (selectedDetail?.meeting.id === meetingId) {
      setSelectedDetail(await getMeetingDetail(meetingId));
    }
  };

  const handleUpdateSettings = async (patch: {
    retainAudioByDefault?: boolean;
    theme?: ThemePreference;
  }) => {
    setSettings(await updateSettings(patch));
  };

  const handleSelectProfile = async (profile: HardwareProfile) => {
    setSettings(await selectHardwareProfile(profile));
    setRuntimeStatus(await getModelsStatus());
  };

  const handleSaveEndpoint = async (url: string | null) => {
    setSettings(await setLoopbackEndpoint(url));
    setRuntimeStatus(await getModelsStatus());
  };

  const visibleCards = cards.filter((c) => !c.dismissed && c.citations.length > 0);
  const rightRailContent =
    qaOpen || visibleCards.length > 0 ? (
      <div style={{ display: "grid", gap: "var(--space-4)" }}>
        {qaOpen && <LiveQaPanel onClose={() => setQaOpen(false)} />}
        <ContextCardPanel
          cards={visibleCards}
          onDismiss={(id) =>
            setCards((prev) => prev.map((c) => (c.id === id ? { ...c, dismissed: true } : c)))
          }
        />
      </div>
    ) : null;

  return (
    <WorkspaceLayout
      activeSection={section}
      sidebarOpen={sidebarOpen}
      rightRailContent={rightRailContent}
      onSelectSection={setSection}
      topBar={
        <MeetingHeaderControls
          title={title}
          isRecording={activeMeeting?.state === "recording"}
          elapsedMs={elapsedMs}
          onTitleChange={setTitle}
          onStart={() => void handleStart()}
          onStop={() => void handleStop()}
          onToggleSidebar={() => setSidebarOpen((v) => !v)}
        />
      }
      bottomBar={
        <TranscriptBar
          segments={segments}
          levels={levels}
          isOpen={transcriptOpen}
          onToggle={() => setTranscriptOpen((v) => !v)}
        />
      }
    >
      {section === "live" && (
        <HybridNotesCanvas
          shorthand={shorthand}
          enhanced={enhanced}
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
          onSearch={(q) => void searchHistory(q).then(setSearchHits)}
          onSelectMeeting={(id) => void handleSelectMeeting(id)}
          onCloseDetail={() => setSelectedDetail(null)}
          onDeleteAudio={(id) => void handleDeleteAudio(id)}
          onExportMarkdown={(id) => void handleExportMarkdown(id)}
        />
      )}
      {section === "knowledge" && <KnowledgeBaseView sources={[]} />}
      {section === "settings" && (
        <SettingsView
          settings={settings}
          probe={probe}
          runtimeStatus={runtimeStatus}
          onUpdateSettings={(patch) => void handleUpdateSettings(patch)}
          onSelectProfile={(p) => void handleSelectProfile(p)}
          onSaveEndpoint={(url) => void handleSaveEndpoint(url)}
        />
      )}
    </WorkspaceLayout>
  );
}
