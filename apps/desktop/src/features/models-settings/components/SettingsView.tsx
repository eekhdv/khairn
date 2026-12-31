import { useEffect, useId, useRef, useState } from "react";
import type {
  AutoRecordMode,
  CalendarSourceConfig,
  HardwareProfile,
  HardwareProfileProbe,
  InstalledModel,
  ModelInstallProgress,
  ProfilePackStatus,
  RuntimeStatus,
  SttLanguage,
  ThemePreference,
  UserSettings,
  WatchedAppRule,
} from "@/shared/api/types";
import { isLoopbackEndpoint } from "@/shared/lib/validate-loopback-url";
import { Button } from "@/shared/ui/Button";
import { NotchedSlider, type NotchedOption } from "@/shared/ui/NotchedSlider";
import { Switch } from "@/shared/ui/Switch";

interface SettingsViewProps {
  settings: UserSettings;
  probe: HardwareProfileProbe | null;
  runtimeStatus?: RuntimeStatus | null;
  installedModels?: InstalledModel[];
  profilePacks?: ProfilePackStatus[];
  installProgress?: ModelInstallProgress | null;
  isInstallingModel?: boolean;
  micMeterRms?: number;
  onUpdateSettings: (patch: {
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
  }) => void;
  macosCalendarPermission?: "authorized" | "notDetermined" | "denied" | "unsupported";
  onConnectMacosCalendar?: () => void;
  onPickCalendarIcs?: () => Promise<string | null>;
  onValidateCalendarSource?: (
    kind: "icsPath" | "loopbackUrl",
    pathOrUrl: string,
  ) => Promise<{ valid: boolean; eventCount: number; message: string }>;
  onUnsuppressApp?: (appId: string) => void;
  onSelectProfile?: (profile: HardwareProfile) => void;
  onInstallProfile?: (profile: HardwareProfile) => void;
  onCancelInstall?: () => void;
  onSaveEndpoint: (url: string | null) => void;
  onImportModel?: () => void;
  onOpenModelsFolder?: () => void;
  onClose?: () => void;
}

const DEFAULT_WATCHED_APPS: WatchedAppRule[] = [
  { id: "zoom", label: "Zoom", enabled: true, isCustom: false },
  { id: "browser", label: "Browser calls", enabled: true, isCustom: false },
  { id: "teams", label: "Teams", enabled: true, isCustom: false },
  { id: "slack", label: "Slack", enabled: true, isCustom: false },
  { id: "discord", label: "Discord", enabled: false, isCustom: false },
];

const GRACE_OPTIONS: NotchedOption[] = [
  { value: 15, label: "15s" },
  { value: 20, label: "20s" },
  { value: 30, label: "30s" },
  { value: 0, label: "Off" },
];

const MODE_META: Array<{ id: HardwareProfile; label: string; desc: string }> = [
  { id: "lite", label: "Lite", desc: "Fastest, lowest memory" },
  { id: "balanced", label: "Balanced", desc: "Best everyday quality" },
  { id: "pro", label: "Pro", desc: "Highest local accuracy" },
];

const MIC_TICK_COUNT = 14;

function formatSizeMb(mb: number): string {
  if (mb >= 1000) return `${(mb / 1024).toFixed(1)} GB`;
  return `${Math.max(1, mb)} MB`;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }
  return `${Math.max(1, Math.round(bytes / (1024 * 1024)))} MB`;
}

function AppGlyph({ id }: { id: string }) {
  switch (id) {
    case "zoom":
      return (
        <svg className="khairn-mono-app-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
          <rect x="1.5" y="3.5" width="9.5" height="9" rx="2" />
          <path d="M11 6.5L14.5 4.5V11.5L11 9.5" />
        </svg>
      );
    case "browser":
      return (
        <svg className="khairn-mono-app-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
          <rect x="2" y="2.5" width="12" height="11" rx="2" />
          <line x1="2" y1="6" x2="14" y2="6" />
        </svg>
      );
    case "teams":
      return (
        <svg className="khairn-mono-app-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
          <circle cx="6.5" cy="5.5" r="2.2" />
          <path d="M2.5 13C2.5 10.8 4.2 9.5 6.5 9.5C8.8 9.5 10.5 10.8 10.5 13" />
          <circle cx="11.5" cy="6.2" r="1.6" />
        </svg>
      );
    case "slack":
      return (
        <svg className="khairn-mono-app-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" aria-hidden="true">
          <line x1="5.5" y1="2.5" x2="4.5" y2="13.5" />
          <line x1="11.5" y1="2.5" x2="10.5" y2="13.5" />
          <line x1="2.5" y1="6" x2="13.5" y2="6" />
          <line x1="2.5" y1="10" x2="13.5" y2="10" />
        </svg>
      );
    case "discord":
      return (
        <svg className="khairn-mono-app-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
          <rect x="2.5" y="4" width="11" height="8" rx="3" />
          <circle cx="6" cy="8" r="1" fill="currentColor" />
          <circle cx="10" cy="8" r="1" fill="currentColor" />
        </svg>
      );
    default:
      return (
        <svg className="khairn-mono-app-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
          <rect x="2.5" y="2.5" width="11" height="11" rx="2.5" />
          <circle cx="8" cy="8" r="2" />
        </svg>
      );
  }
}

export function SettingsView({
  settings,
  probe,
  runtimeStatus = null,
  installedModels = [],
  profilePacks = [],
  installProgress = null,
  isInstallingModel = false,
  micMeterRms = 0,
  onUpdateSettings,
  macosCalendarPermission = "unsupported",
  onConnectMacosCalendar,
  onPickCalendarIcs,
  onValidateCalendarSource,
  onUnsuppressApp,
  onSelectProfile,
  onInstallProfile,
  onCancelInstall,
  onSaveEndpoint,
  onImportModel,
  onOpenModelsFolder,
  onClose,
}: SettingsViewProps) {
  const [endpointDraft, setEndpointDraft] = useState(settings.loopbackEndpoint ?? "");
  const [endpointError, setEndpointError] = useState<string | null>(null);
  const [addingProcess, setAddingProcess] = useState(false);
  const [processDraft, setProcessDraft] = useState("");
  const [calendarLoopbackDraft, setCalendarLoopbackDraft] = useState("");
  const [calendarError, setCalendarError] = useState<string | null>(null);
  const [calendarStatusMsg, setCalendarStatusMsg] = useState<string | null>(null);
  const endpointInputRef = useRef<HTMLInputElement | null>(null);

  const autoRecordLabelId = useId();
  const autoRecordDescId = useId();
  const askFirstLabelId = useId();
  const askFirstDescId = useId();
  const calendarLabelId = useId();
  const calendarDescId = useId();
  const calendarTitleLabelId = useId();
  const calendarTitleDescId = useId();
  const diarizationLabelId = useId();
  const diarizationDescId = useId();
  const followSwitchLabelId = useId();
  const followSwitchDescId = useId();
  const quickNotesLabelId = useId();
  const quickNotesDescId = useId();
  const retainAudioLabelId = useId();
  const retainAudioDescId = useId();
  const languageId = useId();
  const themeId = useId();
  const endpointId = useId();
  const endpointErrorId = useId();
  const customProcessId = useId();

  useEffect(() => {
    setEndpointDraft(settings.loopbackEndpoint ?? "");
  }, [settings.loopbackEndpoint]);

  const handleSaveEndpoint = () => {
    const trimmed = endpointDraft.trim();
    if (!trimmed) {
      setEndpointError(null);
      onSaveEndpoint(null);
      return;
    }
    if (!isLoopbackEndpoint(trimmed)) {
      setEndpointError("Enter a loopback URL using 127.0.0.1, ::1, or unix:///.");
      endpointInputRef.current?.focus();
      return;
    }
    setEndpointError(null);
    onSaveEndpoint(trimmed);
  };

  const autoRecordEnabled = settings.autoRecordEnabled ?? false;
  const autoRecordMode: AutoRecordMode = settings.autoRecordMode ?? "ask";
  const graceSecs = settings.autoRecordGraceSecs ?? 20;
  const followDeviceSwitches = settings.followDeviceSwitches ?? true;
  const watchedApps =
    settings.watchedApps && settings.watchedApps.length > 0
      ? settings.watchedApps
      : DEFAULT_WATCHED_APPS;
  const suppressedApps = settings.suppressedApps ?? [];
  const activeWatchedCount = watchedApps.filter(
    (app) => app.enabled && !suppressedApps.includes(app.id),
  ).length;
  const calendarEnabled = settings.calendarEnabled ?? false;
  const calendarAutoTitle = settings.calendarAutoTitle ?? true;
  const calendarSources = settings.calendarSources ?? [];
  const diarizationEnabled = settings.diarizationEnabled ?? true;
  const isMacHost = probe?.os === "macos";

  const handleAddCalendarIcs = async () => {
    setCalendarError(null);
    setCalendarStatusMsg(null);
    const chosen = onPickCalendarIcs ? await onPickCalendarIcs() : null;
    if (!chosen) return;
    if (calendarSources.some((s) => s.pathOrUrl === chosen)) return;
    if (onValidateCalendarSource) {
      const check = await onValidateCalendarSource("icsPath", chosen);
      if (!check.valid) {
        setCalendarError(check.message);
        return;
      }
      setCalendarStatusMsg(check.message);
    }
    const baseName = chosen.split(/[\\/]/).filter(Boolean).pop() ?? "Local calendar";
    const next: CalendarSourceConfig[] = [
      ...calendarSources,
      {
        id: `ics-${Date.now()}`,
        kind: "icsPath",
        label: baseName,
        pathOrUrl: chosen,
        enabled: true,
      },
    ];
    onUpdateSettings({ calendarSources: next });
  };

  const handleAddCalendarLoopback = async () => {
    const trimmed = calendarLoopbackDraft.trim();
    if (!trimmed) return;
    setCalendarError(null);
    setCalendarStatusMsg(null);
    if (!isLoopbackEndpoint(trimmed)) {
      setCalendarError("Use a local address only: 127.0.0.1, ::1, or unix:///.");
      return;
    }
    if (onValidateCalendarSource) {
      const check = await onValidateCalendarSource("loopbackUrl", trimmed);
      if (!check.valid) {
        setCalendarError(check.message);
        return;
      }
      setCalendarStatusMsg(check.message);
    }
    const next: CalendarSourceConfig[] = [
      ...calendarSources,
      {
        id: `loop-${Date.now()}`,
        kind: "loopbackUrl",
        label: "Loopback calendar",
        pathOrUrl: trimmed,
        enabled: true,
      },
    ];
    onUpdateSettings({ calendarSources: next });
    setCalendarLoopbackDraft("");
  };

  const handleRemoveCalendarSource = (id: string) => {
    onUpdateSettings({
      calendarSources: calendarSources.filter((s) => s.id !== id),
    });
  };

  const litTicks = Math.min(
    MIC_TICK_COUNT,
    Math.max(0, Math.round(micMeterRms * 26)),
  );

  const handleToggleWatchedApp = (id: string, enabled: boolean) => {
    const next = watchedApps.map((rule) =>
      rule.id === id ? { ...rule, enabled } : rule,
    );
    onUpdateSettings({ watchedApps: next });
  };

  const handleAddCustomProcess = () => {
    const label = processDraft.trim();
    if (!label) return;
    const slug = label
      .toLowerCase()
      .replace(/[^a-z0-9._-]+/g, "-")
      .replace(/^-+|-+$/g, "");
    if (!slug) return;
    if (watchedApps.some((r) => r.id.toLowerCase() === slug)) {
      setProcessDraft("");
      setAddingProcess(false);
      return;
    }
    const next: WatchedAppRule[] = [
      ...watchedApps,
      { id: slug, label, enabled: true, isCustom: true },
    ];
    onUpdateSettings({ watchedApps: next });
    setProcessDraft("");
    setAddingProcess(false);
  };

  const handleRemoveCustomProcess = (id: string) => {
    onUpdateSettings({ watchedApps: watchedApps.filter((r) => r.id !== id) });
  };

  const activePack = profilePacks.find((p) => p.profile === settings.activeProfile) ?? null;
  const hasCustomLoopback = Boolean(settings.loopbackEndpoint);
  const activeReady = Boolean(
    activePack?.fullyInstalled || (hasCustomLoopback && runtimeStatus?.sttReady),
  );
  const usingFallback = Boolean(
    !activeReady &&
      (!activePack?.sttInstalled || !activePack?.llmInstalled) &&
      runtimeStatus?.sttReady &&
      runtimeStatus?.llmReady,
  );
  const sttLanguage: SttLanguage = settings.sttLanguage ?? "auto";
  const openQuickNotesOnRecord = settings.openQuickNotesOnRecord ?? true;

  const statusCaption = (() => {
    if (!activePack) {
      return "Installs speech, notes, and embedding models locally on this device.";
    }
    const { sttInstalled, llmInstalled, embeddingInstalled, missingSizeMb } = activePack;
    const size = formatSizeMb(missingSizeMb);
    if (sttInstalled && llmInstalled && !embeddingInstalled) {
      return `~${size} remaining · embedding model needed (speech & notes installed)`;
    }
    if (sttInstalled && embeddingInstalled && !llmInstalled) {
      return `~${size} remaining · notes model needed (speech & embedding installed)`;
    }
    if (llmInstalled && embeddingInstalled && !sttInstalled) {
      return `~${size} remaining · speech model needed (notes & embedding installed)`;
    }
    if (sttInstalled && llmInstalled && embeddingInstalled && activePack.diarizerInstalled === false) {
      return `~${size} remaining · speaker separation model needed`;
    }
    if (sttInstalled) return `~${size} remaining · speech model already installed`;
    if (llmInstalled) return `~${size} remaining · notes model already installed`;
    if (embeddingInstalled) return `~${size} remaining · embedding model already installed`;
    return `~${size} download · speech, notes, and embedding models`;
  })();

  const hasBarProgress =
    installProgress !== null &&
    typeof installProgress.percent === "number" &&
    installProgress.stage === "downloading";

  const progressDetails = (() => {
    if (!installProgress) return null;
    if (installProgress.error) return installProgress.error;
    const parts = [installProgress.message];
    if (
      typeof installProgress.downloadedBytes === "number" &&
      typeof installProgress.totalBytes === "number" &&
      installProgress.totalBytes > 0
    ) {
      const pct =
        typeof installProgress.percent === "number" ? ` (${installProgress.percent}%)` : "";
      parts.push(
        `${formatBytes(installProgress.downloadedBytes)} / ${formatBytes(installProgress.totalBytes)}${pct}`,
      );
    }
    if (typeof installProgress.speedMbps === "number" && installProgress.speedMbps > 0.01) {
      parts.push(`${installProgress.speedMbps.toFixed(1)} MB/s`);
    }
    return parts.join(" · ");
  })();

  return (
    <section className="khairn-settings-sheet" aria-label="Settings">
      {onClose && (
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <h1 style={{ fontSize: "18px", fontWeight: 600, margin: 0 }}>Settings</h1>
          <button
            type="button"
            className="khairn-icon-btn"
            aria-label="Close settings"
            onClick={onClose}
          >
            ×
          </button>
        </div>
      )}

      {/* 1. Auto-record */}
      <div className="khairn-settings-section">
        <div className="khairn-settings-heading">
          <span>Auto-record</span>
          <span
            className="mono"
            style={{
              fontSize: "11px",
              color: autoRecordEnabled ? "var(--sage-text)" : "var(--ink-muted)",
              display: "inline-flex",
              alignItems: "center",
              gap: "5px",
            }}
          >
            <span
              className={`khairn-led-dot${autoRecordEnabled ? "" : " muted"}`}
              aria-hidden="true"
            />
            <span>{autoRecordEnabled ? "Watching" : "Off"}</span>
          </span>
        </div>

        <div className="khairn-settings-row">
          <div className="khairn-row-info">
            <span id={autoRecordLabelId} className="khairn-row-title">
              Auto-record meetings
            </span>
            <span id={autoRecordDescId} className="khairn-row-sub">
              OS stream detection only. No audio captured while idle.
            </span>
          </div>
          <Switch
            id="setting-auto-record"
            tone="sage"
            checked={autoRecordEnabled}
            aria-labelledby={autoRecordLabelId}
            aria-describedby={autoRecordDescId}
            onChange={(next) => onUpdateSettings({ autoRecordEnabled: next })}
          />
        </div>

        <div className="khairn-settings-row">
          <div className="khairn-row-info">
            <span id={askFirstLabelId} className="khairn-row-title">
              Ask before recording
            </span>
            <span id={askFirstDescId} className="khairn-row-sub">
              Show a quiet notification instead of starting immediately.
            </span>
          </div>
          <Switch
            id="setting-ask-first"
            tone="periwinkle"
            checked={autoRecordMode === "ask"}
            aria-labelledby={askFirstLabelId}
            aria-describedby={askFirstDescId}
            onChange={(ask) =>
              onUpdateSettings({ autoRecordMode: ask ? "ask" : "auto" })
            }
          />
        </div>

        <div className="khairn-settings-row">
          <div className="khairn-row-info">
            <span className="khairn-row-title">Auto-stop grace period</span>
            <span className="khairn-row-sub">
              Wait before finishing so reconnects do not split a call.
            </span>
          </div>
          <NotchedSlider
            value={graceSecs}
            options={GRACE_OPTIONS}
            ariaLabel="Auto-stop grace period"
            onChange={(secs) => onUpdateSettings({ autoRecordGraceSecs: secs })}
          />
        </div>
      </div>

      {/* 2. Watched apps */}
      <div className="khairn-settings-section">
        <div className="khairn-settings-heading">
          <span>Watched apps</span>
          <span className="mono" style={{ fontSize: "11px", color: "var(--ink-muted)" }}>
            {activeWatchedCount} active
          </span>
        </div>

        {watchedApps.map((rule) => (
          <div key={rule.id} className="khairn-settings-row">
            <span className="khairn-row-title">
              <AppGlyph id={rule.id} />
              <span>{rule.label}</span>
            </span>
            <div style={{ display: "inline-flex", alignItems: "center", gap: "8px" }}>
              {rule.isCustom && (
                <button
                  type="button"
                  className="khairn-icon-btn"
                  aria-label={`Remove ${rule.label}`}
                  onClick={() => handleRemoveCustomProcess(rule.id)}
                >
                  ×
                </button>
              )}
              <Switch
                tone="sage"
                checked={rule.enabled}
                aria-label={`Watch ${rule.label}`}
                onChange={(next) => handleToggleWatchedApp(rule.id, next)}
              />
            </div>
          </div>
        ))}

        {suppressedApps.length > 0 && (
          <div className="khairn-settings-row">
            <div className="khairn-row-info">
              <span className="khairn-row-title">Paused after discards</span>
              <span className="khairn-row-sub">
                {suppressedApps.join(", ")}
              </span>
            </div>
            <div style={{ display: "flex", flexWrap: "wrap", gap: "6px" }}>
              {suppressedApps.map((appId) => (
                <Button
                  key={appId}
                  variant="quiet"
                  onClick={() => {
                    if (onUnsuppressApp) {
                      onUnsuppressApp(appId);
                    } else {
                      onUpdateSettings({
                        suppressedApps: suppressedApps.filter((s) => s !== appId),
                      });
                    }
                  }}
                >
                  Re-enable {appId}
                </Button>
              ))}
            </div>
          </div>
        )}

        <div className="khairn-settings-row">
          {addingProcess ? (
            <div style={{ display: "flex", gap: "8px", width: "100%", flexWrap: "wrap" }}>
              <label htmlFor={customProcessId} className="sr-only">
                Process or app name
              </label>
              <input
                id={customProcessId}
                className="khairn-input"
                placeholder="App or Flatpak process name (for example element)"
                value={processDraft}
                style={{ flex: "1 1 12rem", minWidth: 0 }}
                onChange={(e) => setProcessDraft(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    handleAddCustomProcess();
                  } else if (e.key === "Escape") {
                    setAddingProcess(false);
                    setProcessDraft("");
                  }
                }}
              />
              <Button variant="primary" onClick={handleAddCustomProcess}>
                Add
              </Button>
              <Button
                variant="quiet"
                onClick={() => {
                  setAddingProcess(false);
                  setProcessDraft("");
                }}
              >
                Cancel
              </Button>
            </div>
          ) : (
            <button
              type="button"
              className="khairn-btn khairn-btn-quiet"
              style={{ paddingInlineStart: 0 }}
              onClick={() => setAddingProcess(true)}
            >
              + Add process
            </button>
          )}
        </div>
      </div>

      {/* 3. Audio */}
      <div className="khairn-settings-section">
        <div className="khairn-settings-heading">
          <span>Audio</span>
          <span className="mono" style={{ fontSize: "11px", color: "var(--ink-muted)" }}>
            PipeWire / CoreAudio
          </span>
        </div>

        <div className="khairn-settings-row">
          <div className="khairn-row-info">
            <span className="khairn-row-title">Live microphone check</span>
            <span className="khairn-row-sub">
              System default. Active only while Settings is open.
            </span>
          </div>
          <div
            className="khairn-mic-meter-groove"
            role="meter"
            aria-label="Live microphone level"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.min(100, Math.round(micMeterRms * 100))}
          >
            {Array.from({ length: MIC_TICK_COUNT }, (_, idx) => (
              <span
                key={idx}
                className={`khairn-mic-tick${idx < litTicks ? " lit" : ""}`}
                data-lit={idx < litTicks ? "true" : "false"}
              />
            ))}
          </div>
        </div>

        <div className="khairn-settings-row">
          <div className="khairn-row-info">
            <span id={followSwitchLabelId} className="khairn-row-title">
              Follow device switches
            </span>
            <span id={followSwitchDescId} className="khairn-row-sub">
              Re-bind audio cleanly if headphones connect mid-call.
            </span>
          </div>
          <Switch
            id="setting-follow-devices"
            tone="periwinkle"
            checked={followDeviceSwitches}
            aria-labelledby={followSwitchLabelId}
            aria-describedby={followSwitchDescId}
            onChange={(next) => onUpdateSettings({ followDeviceSwitches: next })}
          />
        </div>

        <div className="khairn-settings-row">
          <div className="khairn-row-info">
            <span id={retainAudioLabelId} className="khairn-row-title">
              Save audio locally by default
            </span>
            <span id={retainAudioDescId} className="khairn-row-sub">
              Recordings stay on your machine and can be deleted per meeting.
            </span>
          </div>
          <Switch
            id="setting-retain-audio"
            tone="periwinkle"
            checked={settings.retainAudioByDefault}
            aria-labelledby={retainAudioLabelId}
            aria-describedby={retainAudioDescId}
            onChange={(next) => onUpdateSettings({ retainAudioByDefault: next })}
          />
        </div>

        <div className="khairn-settings-row">
          <div className="khairn-row-info">
            <label htmlFor={languageId} className="khairn-row-title">
              Transcription language
            </label>
            <span className="khairn-row-sub">
              Choose Auto-detect or lock speech recognition to one language.
            </span>
          </div>
          <select
            id={languageId}
            className="khairn-input"
            style={{ width: 156 }}
            value={sttLanguage}
            onChange={(e) => onUpdateSettings({ sttLanguage: e.target.value as SttLanguage })}
          >
            <option value="auto">Auto-detect</option>
            <option value="en">English</option>
            <option value="ru">Russian</option>
          </select>
        </div>

        <div className="khairn-settings-row">
          <div className="khairn-row-info">
            <span id={diarizationLabelId} className="khairn-row-title">
              Separate remote speakers
            </span>
            <span id={diarizationDescId} className="khairn-row-sub">
              Label other callers as Speaker 1, Speaker 2 when the speaker model is installed.
            </span>
          </div>
          <Switch
            id="setting-diarization"
            tone="periwinkle"
            checked={diarizationEnabled}
            aria-labelledby={diarizationLabelId}
            aria-describedby={diarizationDescId}
            onChange={(next) => onUpdateSettings({ diarizationEnabled: next })}
          />
        </div>
      </div>

      {/* 4. Calendar */}
      <div className="khairn-settings-section">
        <div className="khairn-settings-heading">
          <span>Calendar</span>
          <span className="mono" style={{ fontSize: "11px", color: "var(--ink-muted)" }}>
            Local only
          </span>
        </div>

        <div className="khairn-settings-row">
          <div className="khairn-row-info">
            <span id={calendarLabelId} className="khairn-row-title">
              Local calendar sync
            </span>
            <span id={calendarDescId} className="khairn-row-sub">
              Read upcoming events on this device only. No cloud calendar login.
            </span>
          </div>
          <Switch
            id="setting-calendar-enabled"
            tone="sage"
            checked={calendarEnabled}
            aria-labelledby={calendarLabelId}
            aria-describedby={calendarDescId}
            onChange={(next) => onUpdateSettings({ calendarEnabled: next })}
          />
        </div>

        {calendarEnabled && (
          <>
            <div className="khairn-settings-row">
              <div className="khairn-row-info">
                <span id={calendarTitleLabelId} className="khairn-row-title">
                  Use calendar titles for new meetings
                </span>
                <span id={calendarTitleDescId} className="khairn-row-sub">
                  Pre-fill untitled calls and improve name spelling from attendees.
                </span>
              </div>
              <Switch
                id="setting-calendar-autotitle"
                tone="periwinkle"
                checked={calendarAutoTitle}
                aria-labelledby={calendarTitleLabelId}
                aria-describedby={calendarTitleDescId}
                onChange={(next) => onUpdateSettings({ calendarAutoTitle: next })}
              />
            </div>

            {isMacHost && onConnectMacosCalendar && (
              <div className="khairn-settings-row">
                <div className="khairn-row-info">
                  <span className="khairn-row-title">macOS Calendar</span>
                  <span className="khairn-row-sub">
                    {macosCalendarPermission === "authorized"
                      ? "Connected to local macOS Calendar cache."
                      : macosCalendarPermission === "denied"
                        ? "Access denied in System Settings > Privacy & Security > Calendars."
                        : "Reads events already synced to this Mac."}
                  </span>
                </div>
                {macosCalendarPermission === "authorized" ? (
                  <span className="khairn-badge khairn-badge-ready">Connected</span>
                ) : (
                  <Button variant="default" onClick={onConnectMacosCalendar}>
                    Connect macOS Calendar
                  </Button>
                )}
              </div>
            )}

            {calendarSources.map((src) => (
              <div key={src.id} className="khairn-settings-row">
                <div className="khairn-row-info">
                  <span className="khairn-row-title">{src.label}</span>
                  <span className="khairn-row-sub mono" style={{ fontSize: "11px" }}>
                    {src.kind === "macosEventKit" ? "System cache" : src.pathOrUrl}
                  </span>
                </div>
                <div style={{ display: "inline-flex", alignItems: "center", gap: "8px" }}>
                  <Switch
                    tone="sage"
                    checked={src.enabled}
                    aria-label={`Use ${src.label}`}
                    onChange={(enabled) =>
                      onUpdateSettings({
                        calendarSources: calendarSources.map((s) =>
                          s.id === src.id ? { ...s, enabled } : s,
                        ),
                      })
                    }
                  />
                  <button
                    type="button"
                    className="khairn-icon-btn"
                    aria-label={`Remove ${src.label}`}
                    onClick={() => handleRemoveCalendarSource(src.id)}
                  >
                    ×
                  </button>
                </div>
              </div>
            ))}

            <div className="khairn-settings-row" style={{ flexWrap: "wrap", gap: "8px" }}>
              {onPickCalendarIcs && (
                <button
                  type="button"
                  className="khairn-btn khairn-btn-quiet"
                  style={{ paddingInlineStart: 0 }}
                  onClick={() => void handleAddCalendarIcs()}
                >
                  + Add .ics file
                </button>
              )}
              <details style={{ width: "100%" }}>
                <summary
                  style={{
                    cursor: "pointer",
                    fontSize: "12px",
                    color: "var(--ink-muted)",
                    paddingBlock: "2px",
                  }}
                >
                  Local loopback URL (Radicale, DavMail)
                </summary>
                <div style={{ display: "flex", gap: "8px", marginTop: "8px", flexWrap: "wrap" }}>
                  <input
                    className="khairn-input"
                    aria-label="Local calendar loopback URL"
                    placeholder="http://127.0.0.1:5232/user/cal.ics"
                    value={calendarLoopbackDraft}
                    style={{ flex: "1 1 12rem", minWidth: 0 }}
                    onChange={(e) => {
                      setCalendarLoopbackDraft(e.target.value);
                      if (calendarError) setCalendarError(null);
                    }}
                  />
                  <Button variant="default" onClick={() => void handleAddCalendarLoopback()}>
                    Add
                  </Button>
                </div>
              </details>
              {calendarError && (
                <div role="alert" style={{ fontSize: "12px", color: "var(--coral)", width: "100%" }}>
                  {calendarError}
                </div>
              )}
              {calendarStatusMsg && !calendarError && (
                <div role="status" style={{ fontSize: "12px", color: "var(--sage-text)", width: "100%" }}>
                  {calendarStatusMsg}
                </div>
              )}
            </div>
          </>
        )}
      </div>

      {/* 5. Local AI mode */}
      <div id="local-models-section" className="khairn-settings-section" style={{ gap: "14px" }}>
        <div className="khairn-settings-heading">
          <span>Local AI mode</span>
          {probe && (
            <span className="mono" style={{ fontSize: "11px", color: "var(--ink-muted)" }}>
              {probe.totalMemoryMb ? `${Math.round(probe.totalMemoryMb / 1024)} GB RAM · ` : ""}
              {probe.acceleration ?? probe.arch}
            </span>
          )}
        </div>

        <div className="khairn-mode-grid">
          {MODE_META.map((mode) => {
            const pack = profilePacks.find((p) => p.profile === mode.id);
            const isSelected = settings.activeProfile === mode.id;
            const isRecommended = probe?.recommendedProfile === mode.id;
            const isInstalled = Boolean(pack?.fullyInstalled);
            return (
              <button
                key={mode.id}
                type="button"
                className="khairn-mode-card"
                aria-pressed={isSelected}
                disabled={isInstallingModel}
                onClick={() => onSelectProfile?.(mode.id)}
              >
                <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                  <span style={{ fontWeight: 600, fontSize: "var(--text-md)" }}>{mode.label}</span>
                  {isRecommended && (
                    <span className="khairn-badge khairn-badge-rec">Recommended</span>
                  )}
                  {isInstalled && (
                    <span className="khairn-badge khairn-badge-ready">Installed</span>
                  )}
                </div>
                <span style={{ fontSize: "var(--text-xs)", color: "var(--ink-secondary)" }}>
                  {mode.desc}
                </span>
              </button>
            );
          })}
        </div>

        {activeReady ? (
          <div style={{ fontSize: "var(--text-sm)", color: "var(--sage-text)", fontWeight: 500 }}>
            Ready · Installed on this device
          </div>
        ) : (
          (onInstallProfile || (isInstallingModel && onCancelInstall)) && (
            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                flexWrap: "wrap",
                gap: "12px",
                padding: "12px 0",
                borderBottom: "1px solid var(--hairline)",
              }}
            >
              <span style={{ fontSize: "var(--text-sm)", color: "var(--ink-secondary)", flex: "1 1 12rem" }}>
                {statusCaption}
              </span>
              {isInstallingModel && onCancelInstall ? (
                <Button variant="default" onClick={onCancelInstall}>
                  Cancel
                </Button>
              ) : (
                <Button
                  variant="primary"
                  disabled={isInstallingModel}
                  onClick={() => onInstallProfile?.(settings.activeProfile)}
                >
                  {isInstallingModel ? "Installing…" : "Install"}
                </Button>
              )}
            </div>
          )
        )}

        <div style={{ fontSize: "var(--text-xs)", color: "var(--ink-muted)" }}>
          Khairn works offline. The internet is only used when you click Install here to download local model files.
        </div>

        {usingFallback && !isInstallingModel && (
          <div style={{ fontSize: "var(--text-xs)", color: "var(--ink-muted)" }}>
            Using installed fallback models until this mode is downloaded.
          </div>
        )}

        {hasBarProgress && (
          <div
            className="khairn-progress-track"
            role="progressbar"
            aria-label="Model download progress"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={installProgress.percent ?? 0}
          >
            <div
              className="khairn-progress-fill"
              style={{ width: `${Math.max(2, installProgress.percent ?? 0)}%` }}
            />
          </div>
        )}

        {progressDetails && !installProgress?.error && (
          <div role="status" aria-live="polite" className="mono" style={{ fontSize: "var(--text-xs)", color: "var(--ink-secondary)" }}>
            {progressDetails}
          </div>
        )}

        {installProgress?.error && (
          <div role="alert" style={{ fontSize: "var(--text-xs)", color: "var(--coral)" }}>
            {installProgress.error}
          </div>
        )}
      </div>

      {/* 5. Workspace & Advanced */}
      <div className="khairn-settings-section">
        <div className="khairn-settings-heading">
          <span>Workspace</span>
        </div>

        <div className="khairn-settings-row">
          <div className="khairn-row-info">
            <label htmlFor={themeId} className="khairn-row-title">
              Appearance
            </label>
            <span className="khairn-row-sub">
              Follow system or choose Warm Chalk or Matte Graphite.
            </span>
          </div>
          <select
            id={themeId}
            className="khairn-input"
            style={{ width: 156 }}
            value={settings.theme}
            onChange={(e) => onUpdateSettings({ theme: e.target.value as ThemePreference })}
          >
            <option value="system">System</option>
            <option value="light">Light</option>
            <option value="dark">Dark</option>
          </select>
        </div>

        <div className="khairn-settings-row">
          <div className="khairn-row-info">
            <span id={quickNotesLabelId} className="khairn-row-title">
              Open floating notes window on record
            </span>
            <span id={quickNotesDescId} className="khairn-row-sub">
              Pin a compact quick-notes window above other apps when recording starts, if supported by your window manager.
            </span>
          </div>
          <Switch
            id="setting-quick-notes"
            tone="periwinkle"
            checked={openQuickNotesOnRecord}
            aria-labelledby={quickNotesLabelId}
            aria-describedby={quickNotesDescId}
            onChange={(next) => onUpdateSettings({ openQuickNotesOnRecord: next })}
          />
        </div>

        <details style={{ paddingTop: "12px", borderTop: "1px solid var(--hairline)", fontSize: "var(--text-sm)" }}>
          <summary style={{ cursor: "pointer", fontWeight: 500, color: "var(--ink-secondary)" }}>
            Advanced
          </summary>

          <div style={{ display: "grid", gap: "16px", marginTop: "14px" }}>
            <div style={{ display: "grid", gap: "8px" }}>
              <label htmlFor={endpointId} style={{ fontWeight: 500 }}>
                Custom loopback endpoint (Ollama)
              </label>
              <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
                <input
                  ref={endpointInputRef}
                  id={endpointId}
                  className="khairn-input"
                  placeholder="http://127.0.0.1:11434"
                  value={endpointDraft}
                  aria-invalid={Boolean(endpointError)}
                  aria-describedby={endpointError ? endpointErrorId : undefined}
                  onChange={(e) => {
                    setEndpointDraft(e.target.value);
                    if (endpointError) setEndpointError(null);
                  }}
                  style={{ flex: "1 1 12rem", minWidth: 0 }}
                />
                <Button onClick={handleSaveEndpoint}>Save</Button>
              </div>
              {endpointError && (
                <div id={endpointErrorId} role="alert" style={{ fontSize: "var(--text-xs)", color: "var(--coral)" }}>
                  {endpointError}
                </div>
              )}
              {runtimeStatus && (
                <div style={{ fontSize: "var(--text-xs)", color: "var(--ink-muted)" }}>
                  Active runtime: {runtimeStatus.activeBackend}
                </div>
              )}
            </div>

            <div style={{ display: "grid", gap: "8px" }}>
              <div style={{ fontWeight: 500 }}>Installed files</div>
              {installedModels.length === 0 ? (
                <div style={{ fontSize: "var(--text-xs)", color: "var(--ink-muted)" }}>
                  No local model files detected yet.
                </div>
              ) : (
                <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: "4px" }}>
                  {installedModels.map((model) => (
                    <li
                      key={model.path}
                      style={{
                        display: "flex",
                        justifyContent: "space-between",
                        gap: "12px",
                        fontSize: "var(--text-xs)",
                        paddingBottom: "4px",
                        borderBottom: "1px solid var(--hairline)",
                      }}
                    >
                      <span style={{ minWidth: 0, overflowWrap: "break-word" }}>
                        <strong>{model.id}</strong>{" "}
                        <span style={{ color: "var(--ink-muted)" }}>
                          ({model.runtime} · {model.role})
                        </span>
                      </span>
                      <span className="mono" style={{ color: "var(--ink-secondary)", flexShrink: 0 }}>
                        {Math.max(1, Math.round(model.sizeBytes / (1024 * 1024)))} MB
                      </span>
                    </li>
                  ))}
                </ul>
              )}

              {(onImportModel || onOpenModelsFolder) && (
                <div style={{ display: "flex", gap: "8px", flexWrap: "wrap", marginTop: "4px" }}>
                  {onImportModel && (
                    <Button disabled={isInstallingModel} onClick={onImportModel}>
                      Import local model…
                    </Button>
                  )}
                  {onOpenModelsFolder && (
                    <Button variant="quiet" onClick={onOpenModelsFolder}>
                      Open models folder
                    </Button>
                  )}
                </div>
              )}
            </div>
          </div>
        </details>
      </div>
    </section>
  );
}
