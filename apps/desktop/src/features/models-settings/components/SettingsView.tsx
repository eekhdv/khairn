import { useEffect, useState } from "react";
import type {
  HardwareProfile,
  HardwareProfileProbe,
  InstalledModel,
  ModelInstallProgress,
  ModelInstallTarget,
  RuntimeStatus,
  ThemePreference,
  UserSettings,
} from "@/shared/api/types";
import { isLoopbackEndpoint } from "@/shared/lib/validate-loopback-url";
import { Button } from "@/shared/ui/Button";

interface SettingsViewProps {
  settings: UserSettings;
  probe: HardwareProfileProbe | null;
  runtimeStatus?: RuntimeStatus | null;
  installedModels?: InstalledModel[];
  installProgress?: ModelInstallProgress | null;
  isInstallingModel?: boolean;
  onUpdateSettings: (patch: { retainAudioByDefault?: boolean; theme?: ThemePreference }) => void;
  onSelectProfile?: (profile: HardwareProfile) => void;
  onSaveEndpoint: (url: string | null) => void;
  onInstallModel?: (target: ModelInstallTarget) => void;
  onImportModel?: () => void;
  onOpenModelsFolder?: () => void;
}

export function SettingsView({
  settings,
  probe,
  runtimeStatus = null,
  installedModels = [],
  installProgress = null,
  isInstallingModel = false,
  onUpdateSettings,
  onSelectProfile,
  onSaveEndpoint,
  onInstallModel,
  onImportModel,
  onOpenModelsFolder,
}: SettingsViewProps) {
  const [endpointDraft, setEndpointDraft] = useState(settings.loopbackEndpoint ?? "");
  const [endpointError, setEndpointError] = useState<string | null>(null);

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
      setEndpointError("Only loopback endpoints (127.0.0.1, ::1, or unix:///) are allowed.");
      return;
    }
    setEndpointError(null);
    onSaveEndpoint(trimmed);
  };

  return (
    <section className="khairn-sanctuary-inner" aria-label="Settings">
      <h1 style={{ fontSize: 20, fontWeight: 600, marginTop: 0 }}>Settings</h1>

      <div style={{ display: "grid", gap: "var(--space-6)", marginTop: "var(--space-6)" }}>
        <label style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: "var(--space-4)" }}>
          <div>
            <div style={{ fontWeight: 500 }}>Save audio locally by default</div>
            <div style={{ fontSize: 13, color: "var(--ink-secondary)" }}>
              Recordings stay on your machine and can be deleted per meeting.
            </div>
          </div>
          <input
            type="checkbox"
            checked={settings.retainAudioByDefault}
            onChange={(e) => onUpdateSettings({ retainAudioByDefault: e.target.checked })}
          />
        </label>

        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <div>
            <div style={{ fontWeight: 500 }}>Appearance</div>
            <div style={{ fontSize: 13, color: "var(--ink-secondary)" }}>
              Follow system or choose light / dark stone theme.
            </div>
          </div>
          <select
            className="khairn-input"
            style={{ width: 140 }}
            aria-label="Theme preference"
            value={settings.theme}
            onChange={(e) => onUpdateSettings({ theme: e.target.value as ThemePreference })}
          >
            <option value="system">System</option>
            <option value="light">Light</option>
            <option value="dark">Dark</option>
          </select>
        </div>

        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <div>
            <div style={{ fontWeight: 500 }}>Hardware profile</div>
            <div style={{ fontSize: 13, color: "var(--ink-secondary)" }}>
              Select local model size and GPU offloading budget.
            </div>
          </div>
          <select
            className="khairn-input"
            style={{ width: 140 }}
            aria-label="Hardware profile"
            value={settings.activeProfile}
            onChange={(e) => onSelectProfile?.(e.target.value as HardwareProfile)}
          >
            <option value="lite">Lite</option>
            <option value="balanced">Balanced</option>
            <option value="pro">Pro</option>
          </select>
        </div>

        <div style={{ display: "grid", gap: "var(--space-2)" }}>
          <div style={{ fontWeight: 500 }}>Local model endpoint (loopback only)</div>
          <div style={{ display: "flex", gap: "var(--space-2)" }}>
            <input
              className="khairn-input"
              aria-label="Loopback endpoint"
              placeholder="http://127.0.0.1:11434"
              value={endpointDraft}
              onChange={(e) => setEndpointDraft(e.target.value)}
            />
            <Button onClick={handleSaveEndpoint}>Save</Button>
          </div>
          {endpointError && (
            <div role="alert" style={{ fontSize: 12, color: "var(--signal-recording)" }}>
              {endpointError}
            </div>
          )}
          {runtimeStatus && (
            <div style={{ fontSize: 12, color: "var(--ink-muted)" }}>
              Active runtime: {runtimeStatus.activeBackend}
            </div>
          )}
          {runtimeStatus && !runtimeStatus.sttReady && (
            <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
              Local speech-to-text is not set up yet. Install a Whisper model below for live
              transcription.
            </div>
          )}
        </div>

        {probe && (
          <div
            style={{
              padding: "var(--space-4)",
              borderRadius: "var(--radius-md)",
              border: "1px solid var(--border-hairline)",
              fontSize: 13,
              color: "var(--ink-secondary)",
              display: "flex",
              justifyContent: "space-between",
              alignItems: "center",
              gap: "var(--space-4)",
            }}
          >
            <div style={{ minWidth: 0 }}>
              <strong style={{ color: "var(--ink-primary)" }}>Hardware</strong> · {probe.os}/{probe.arch} ·{" "}
              <span className="tabular-nums">{probe.logicalCpus}</span> CPUs
              {probe.totalMemoryMb ? (
                <>
                  {" "}
                  · <span className="tabular-nums">{Math.round(probe.totalMemoryMb / 1024)}</span> GB RAM
                </>
              ) : null}
              {probe.acceleration ? ` · ${probe.gpuVendor ? `${probe.gpuVendor} ` : ""}${probe.acceleration}` : null}
              {" "}· recommended profile: <strong>{probe.recommendedProfile}</strong>
            </div>
            {onSelectProfile && probe.recommendedProfile !== settings.activeProfile && (
              <Button
                style={{ flexShrink: 0 }}
                onClick={() => onSelectProfile(probe.recommendedProfile)}
              >
                Use recommended
              </Button>
            )}
          </div>
        )}

        <div id="local-models-section" style={{ display: "grid", gap: "var(--space-3)" }}>
          <div style={{ fontWeight: 500 }}>Installed local model bundles</div>
          {installedModels.length === 0 ? (
            <div style={{ fontSize: 13, color: "var(--ink-muted)" }}>
              No local LiteRT-LM, GGUF, or whisper.cpp bundles detected yet.
            </div>
          ) : (
            <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: "var(--space-2)" }}>
              {installedModels.map((model) => (
                <li
                  key={model.path}
                  style={{
                    display: "flex",
                    justifyContent: "space-between",
                    fontSize: 13,
                    paddingBottom: "var(--space-2)",
                    borderBottom: "1px solid var(--border-hairline)",
                  }}
                >
                  <span>
                    <strong>{model.id}</strong>{" "}
                    <span style={{ color: "var(--ink-muted)" }}>
                      ({model.runtime} · {model.role})
                    </span>
                  </span>
                  <span className="tabular-nums" style={{ color: "var(--ink-secondary)" }}>
                    {Math.max(1, Math.round(model.sizeBytes / (1024 * 1024)))} MB
                  </span>
                </li>
              ))}
            </ul>
          )}

          {(onInstallModel || onImportModel || onOpenModelsFolder) && (
            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                gap: "var(--space-2)",
                marginTop: "var(--space-2)",
              }}
            >
              {onInstallModel && (
                <>
                  <Button
                    variant="primary"
                    disabled={isInstallingModel}
                    onClick={() => onInstallModel("whisperBase")}
                  >
                    Install Whisper Base (~148 MB)
                  </Button>
                  <Button
                    disabled={isInstallingModel}
                    onClick={() => onInstallModel("whisperSmall")}
                  >
                    Install Whisper Small (~488 MB)
                  </Button>
                  <Button
                    disabled={isInstallingModel}
                    onClick={() => onInstallModel("ollamaRecommended")}
                  >
                    Pull local Ollama models
                  </Button>
                </>
              )}
              {onImportModel && (
                <Button disabled={isInstallingModel} onClick={onImportModel}>
                  Import local model...
                </Button>
              )}
              {onOpenModelsFolder && (
                <Button variant="quiet" onClick={onOpenModelsFolder}>
                  Open models folder
                </Button>
              )}
            </div>
          )}

          {installProgress && (
            <div
              role={installProgress.error ? "alert" : "status"}
              style={{
                fontSize: 13,
                color: installProgress.error ? "var(--signal-recording)" : "var(--ink-secondary)",
              }}
            >
              {installProgress.error ?? installProgress.message}
            </div>
          )}
        </div>
      </div>
    </section>
  );
}
