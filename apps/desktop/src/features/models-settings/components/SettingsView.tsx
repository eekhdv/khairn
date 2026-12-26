import { useEffect, useState } from "react";
import type {
  HardwareProfile,
  HardwareProfileProbe,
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
  onUpdateSettings: (patch: { retainAudioByDefault?: boolean; theme?: ThemePreference }) => void;
  onSelectProfile?: (profile: HardwareProfile) => void;
  onSaveEndpoint: (url: string | null) => void;
}

export function SettingsView({
  settings,
  probe,
  runtimeStatus = null,
  onUpdateSettings,
  onSelectProfile,
  onSaveEndpoint,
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
        </div>

        {probe && (
          <div
            style={{
              padding: "var(--space-4)",
              borderRadius: "var(--radius-md)",
              border: "1px solid var(--border-hairline)",
              fontSize: 13,
              color: "var(--ink-secondary)",
            }}
          >
            <strong style={{ color: "var(--ink-primary)" }}>Hardware</strong> · {probe.os}/{probe.arch} ·{" "}
            <span className="tabular-nums">{probe.logicalCpus}</span> CPUs · recommended profile:{" "}
            <strong>{probe.recommendedProfile}</strong>
          </div>
        )}
      </div>
    </section>
  );
}
