import { useEffect, useId, useRef, useState } from "react";
import type {
  HardwareProfile,
  HardwareProfileProbe,
  InstalledModel,
  ModelInstallProgress,
  ProfilePackStatus,
  RuntimeStatus,
  SttLanguage,
  ThemePreference,
  UserSettings,
} from "@/shared/api/types";
import { isLoopbackEndpoint } from "@/shared/lib/validate-loopback-url";
import { Button } from "@/shared/ui/Button";
import { ModalDialog } from "@/shared/ui/ModalDialog";
import { Switch } from "@/shared/ui/Switch";

interface SettingsViewProps {
  settings: UserSettings;
  probe: HardwareProfileProbe | null;
  runtimeStatus?: RuntimeStatus | null;
  installedModels?: InstalledModel[];
  profilePacks?: ProfilePackStatus[];
  installProgress?: ModelInstallProgress | null;
  isInstallingModel?: boolean;
  onUpdateSettings: (patch: {
    retainAudioByDefault?: boolean;
    theme?: ThemePreference;
    sttLanguage?: SttLanguage;
    openQuickNotesOnRecord?: boolean;
  }) => void;
  onSelectProfile?: (profile: HardwareProfile) => void;
  onInstallProfile?: (profile: HardwareProfile) => void;
  onCancelInstall?: () => void;
  onSaveEndpoint: (url: string | null) => void;
  onImportModel?: () => void;
  onOpenModelsFolder?: () => void;
  onClose?: () => void;
}

const MODE_META: Array<{ id: HardwareProfile; label: string; desc: string }> = [
  { id: "lite", label: "Lite", desc: "Fastest, lowest memory" },
  { id: "balanced", label: "Balanced", desc: "Best everyday quality" },
  { id: "pro", label: "Pro", desc: "Highest local accuracy" },
];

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

export function SettingsView({
  settings,
  probe,
  runtimeStatus = null,
  installedModels = [],
  profilePacks = [],
  installProgress = null,
  isInstallingModel = false,
  onUpdateSettings,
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
  const endpointInputRef = useRef<HTMLInputElement | null>(null);

  const titleId = useId();
  const quickNotesLabelId = useId();
  const quickNotesDescId = useId();
  const retainAudioLabelId = useId();
  const retainAudioDescId = useId();
  const languageId = useId();
  const themeId = useId();
  const endpointId = useId();
  const endpointErrorId = useId();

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
    if (sttInstalled) {
      return `~${size} remaining · speech model already installed`;
    }
    if (llmInstalled) {
      return `~${size} remaining · notes model already installed`;
    }
    if (embeddingInstalled) {
      return `~${size} remaining · embedding model already installed`;
    }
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

  const content = (
    <div className={onClose ? "khairn-settings-modal" : "khairn-sanctuary-inner"}>
      <div className={onClose ? "khairn-settings-header" : undefined}>
        <h1
          id={titleId}
          style={{ fontSize: "var(--text-lg)", fontWeight: 600, margin: 0 }}
        >
          Settings
        </h1>
        {onClose && (
          <button
            type="button"
            className="khairn-icon-btn"
            aria-label="Close settings"
            data-autofocus
            onClick={onClose}
          >
            ×
          </button>
        )}
      </div>

      <div
        className={onClose ? "khairn-settings-body" : undefined}
        style={!onClose ? { display: "grid", gap: "var(--space-5)", marginTop: "var(--space-5)" } : undefined}
      >
        <div id="local-models-section" style={{ display: "grid", gap: "var(--space-3)" }}>
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: "var(--space-2)" }}>
            <div style={{ fontWeight: 500 }}>Local AI mode</div>
            {probe && (
              <span style={{ fontSize: "var(--text-xs)", color: "var(--ink-muted)" }}>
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
                  <span style={{ fontSize: "var(--text-xs)", color: "var(--ink-secondary)" }}>{mode.desc}</span>
                </button>
              );
            })}
          </div>

          {activeReady ? (
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: "var(--space-2)",
                fontSize: "var(--text-sm)",
                color: "var(--signal-live)",
                fontWeight: 500,
              }}
            >
              <span>Ready · Installed on this device</span>
            </div>
          ) : (
            (onInstallProfile || (isInstallingModel && onCancelInstall)) && (
              <div
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  flexWrap: "wrap",
                  gap: "var(--space-3)",
                  padding: "var(--space-3)",
                  border: "1px solid var(--border-hairline)",
                  borderRadius: "var(--radius-md)",
                  background: "var(--bg-canvas)",
                }}
              >
                <span style={{ fontSize: "var(--text-sm)", color: "var(--ink-secondary)", minWidth: 0, flex: "1 1 12rem" }}>
                  {statusCaption}
                </span>
                {isInstallingModel && onCancelInstall ? (
                  <Button
                    variant="default"
                    onClick={onCancelInstall}
                    style={{ flexShrink: 0 }}
                  >
                    Cancel
                  </Button>
                ) : (
                  <Button
                    variant="primary"
                    disabled={isInstallingModel}
                    onClick={() => onInstallProfile?.(settings.activeProfile)}
                    style={{ flexShrink: 0 }}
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

          <div
            role="status"
            aria-live="polite"
            className="tabular-nums"
            style={{
              fontSize: "var(--text-xs)",
              color: "var(--ink-secondary)",
              minHeight: progressDetails && !installProgress?.error ? undefined : 0,
            }}
          >
            {installProgress && !installProgress.error ? progressDetails : ""}
          </div>
          {installProgress?.error && (
            <div
              role="alert"
              style={{
                fontSize: "var(--text-xs)",
                color: "var(--signal-error)",
              }}
            >
              {installProgress.error}
            </div>
          )}
        </div>

        <div
          style={{
            display: "grid",
            gap: "var(--space-4)",
            paddingTop: "var(--space-4)",
            borderTop: "1px solid var(--border-hairline)",
          }}
        >
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: "var(--space-4)" }}>
            <div style={{ minWidth: 0 }}>
              <div id={quickNotesLabelId} style={{ fontWeight: 500, fontSize: "var(--text-md)" }}>
                Open floating notes window on record
              </div>
              <div id={quickNotesDescId} style={{ fontSize: "var(--text-xs)", color: "var(--ink-secondary)" }}>
                Pin a compact quick-notes window above other apps when recording starts, if supported by your window manager.
              </div>
            </div>
            <Switch
              id="setting-quick-notes"
              checked={openQuickNotesOnRecord}
              aria-labelledby={quickNotesLabelId}
              aria-describedby={quickNotesDescId}
              onChange={(next) => onUpdateSettings({ openQuickNotesOnRecord: next })}
            />
          </div>

          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: "var(--space-4)" }}>
            <div style={{ minWidth: 0 }}>
              <div id={retainAudioLabelId} style={{ fontWeight: 500, fontSize: "var(--text-md)" }}>
                Save audio locally by default
              </div>
              <div id={retainAudioDescId} style={{ fontSize: "var(--text-xs)", color: "var(--ink-secondary)" }}>
                Recordings stay on your machine and can be deleted per meeting.
              </div>
            </div>
            <Switch
              id="setting-retain-audio"
              checked={settings.retainAudioByDefault}
              aria-labelledby={retainAudioLabelId}
              aria-describedby={retainAudioDescId}
              onChange={(next) => onUpdateSettings({ retainAudioByDefault: next })}
            />
          </div>

          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: "var(--space-4)" }}>
            <div style={{ minWidth: 0 }}>
              <label htmlFor={languageId} style={{ fontWeight: 500, fontSize: "var(--text-md)", display: "block" }}>
                Transcription language
              </label>
              <div style={{ fontSize: "var(--text-xs)", color: "var(--ink-secondary)" }}>
                Choose Auto-detect or lock speech recognition to one language.
              </div>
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

          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: "var(--space-4)" }}>
            <div style={{ minWidth: 0 }}>
              <label htmlFor={themeId} style={{ fontWeight: 500, fontSize: "var(--text-md)", display: "block" }}>
                Appearance
              </label>
              <div style={{ fontSize: "var(--text-xs)", color: "var(--ink-secondary)" }}>
                Follow system or choose light / dark neutral theme.
              </div>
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
        </div>

        <details
          style={{
            paddingTop: "var(--space-3)",
            borderTop: "1px solid var(--border-hairline)",
            fontSize: "var(--text-sm)",
          }}
        >
          <summary style={{ cursor: "pointer", fontWeight: 500, color: "var(--ink-secondary)" }}>
            Advanced
          </summary>

          <div style={{ display: "grid", gap: "var(--space-4)", marginTop: "var(--space-4)" }}>
            <div style={{ display: "grid", gap: "var(--space-2)" }}>
              <label htmlFor={endpointId} style={{ fontWeight: 500 }}>
                Custom loopback endpoint (Ollama)
              </label>
              <div style={{ display: "flex", gap: "var(--space-2)", flexWrap: "wrap" }}>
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
                <div
                  id={endpointErrorId}
                  role="alert"
                  style={{ fontSize: "var(--text-xs)", color: "var(--signal-error)" }}
                >
                  {endpointError}
                </div>
              )}
              {runtimeStatus && (
                <div style={{ fontSize: "var(--text-xs)", color: "var(--ink-muted)" }}>
                  Active runtime: {runtimeStatus.activeBackend}
                </div>
              )}
            </div>

            <div style={{ display: "grid", gap: "var(--space-2)" }}>
              <div style={{ fontWeight: 500 }}>Installed files</div>
              {installedModels.length === 0 ? (
                <div style={{ fontSize: "var(--text-xs)", color: "var(--ink-muted)" }}>
                  No local model files detected yet.
                </div>
              ) : (
                <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: "var(--space-1)" }}>
                  {installedModels.map((model) => (
                    <li
                      key={model.path}
                      style={{
                        display: "flex",
                        justifyContent: "space-between",
                        gap: "var(--space-3)",
                        fontSize: "var(--text-xs)",
                        paddingBottom: "var(--space-1)",
                        borderBottom: "1px solid var(--border-hairline)",
                      }}
                    >
                      <span style={{ minWidth: 0, overflowWrap: "break-word" }}>
                        <strong>{model.id}</strong>{" "}
                        <span style={{ color: "var(--ink-muted)" }}>
                          ({model.runtime} · {model.role})
                        </span>
                      </span>
                      <span className="tabular-nums" style={{ color: "var(--ink-secondary)", flexShrink: 0 }}>
                        {Math.max(1, Math.round(model.sizeBytes / (1024 * 1024)))} MB
                      </span>
                    </li>
                  ))}
                </ul>
              )}

              {(onImportModel || onOpenModelsFolder) && (
                <div style={{ display: "flex", gap: "var(--space-2)", flexWrap: "wrap", marginTop: "var(--space-1)" }}>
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
    </div>
  );

  if (onClose) {
    return (
      <ModalDialog ariaLabelledBy={titleId} size="wide" onClose={onClose}>
        {content}
      </ModalDialog>
    );
  }
  return content;
}
