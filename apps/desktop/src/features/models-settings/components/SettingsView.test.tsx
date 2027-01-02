import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { SettingsView } from "./SettingsView";

describe("SettingsView", () => {
  it("highlights recommended mode, installs selected mode with one button, and updates STT language", () => {
    const onSelectProfile = vi.fn();
    const onInstallProfile = vi.fn();
    const onUpdateSettings = vi.fn();
    const onClose = vi.fn();

    render(
      <SettingsView
        settings={{
          retainAudioByDefault: true,
          theme: "system",
          activeProfile: "lite",
          loopbackEndpoint: null,
          sttLanguage: "auto",
        }}
        probe={{
          os: "macos",
          arch: "aarch64",
          logicalCpus: 8,
          totalMemoryMb: 8192,
          gpuVendor: "Apple",
          acceleration: "metal",
          recommendedProfile: "lite",
        }}
        profilePacks={[
          {
            profile: "lite",
            sttInstalled: true,
            llmInstalled: false,
            embeddingInstalled: false,
            fullyInstalled: false,
            totalSizeMb: 1579,
            missingSizeMb: 1541,
          },
          {
            profile: "balanced",
            sttInstalled: false,
            llmInstalled: false,
            embeddingInstalled: false,
            fullyInstalled: false,
            totalSizeMb: 2970,
            missingSizeMb: 2970,
          },
          {
            profile: "pro",
            sttInstalled: false,
            llmInstalled: false,
            embeddingInstalled: false,
            fullyInstalled: false,
            totalSizeMb: 5947,
            missingSizeMb: 5947,
          },
        ]}
        onUpdateSettings={onUpdateSettings}
        onSelectProfile={onSelectProfile}
        onInstallProfile={onInstallProfile}
        onSaveEndpoint={vi.fn()}
        onClose={onClose}
      />,
    );

    expect(screen.getByText("Recommended")).toBeInTheDocument();
    expect(screen.getByText(/speech model already installed/i)).toBeInTheDocument();
    expect(
      screen.getByText(
        "Khairn works offline. The internet is only used when you click Install here to download local model files.",
      ),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Install" }));
    expect(onInstallProfile).toHaveBeenCalledWith("lite");

    fireEvent.change(screen.getByLabelText("Transcription language"), { target: { value: "ru" } });
    expect(onUpdateSettings).toHaveBeenCalledWith({ sttLanguage: "ru" });

    const quickNotesSwitch = screen.getByRole("switch", {
      name: "Open floating notes window on record",
    });
    expect(quickNotesSwitch).toHaveAttribute("aria-checked", "true");
    fireEvent.click(quickNotesSwitch);
    expect(onUpdateSettings).toHaveBeenCalledWith({ openQuickNotesOnRecord: false });

    fireEvent.click(screen.getByRole("button", { name: "Close settings" }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("hides Install button and shows Ready when active mode is already installed", () => {
    render(
      <SettingsView
        settings={{
          retainAudioByDefault: true,
          theme: "system",
          activeProfile: "balanced",
          loopbackEndpoint: null,
          sttLanguage: "en",
        }}
        probe={null}
        profilePacks={[
          {
            profile: "balanced",
            sttInstalled: true,
            llmInstalled: true,
            embeddingInstalled: true,
            fullyInstalled: true,
            totalSizeMb: 2970,
            missingSizeMb: 0,
          },
        ]}
        runtimeStatus={{
          activeProfile: "balanced",
          activeBackend: "llama-cpp:qwen2.5-3b-instruct-q4_k_m.gguf",
          sttReady: true,
          llmReady: true,
          embedderReady: true,
          schedulerDepth: 0,
          scheduler: { p0: 0, p1: 0, p2: 0, p3: 0, total: 0 },
        }}
        onUpdateSettings={vi.fn()}
        onInstallProfile={vi.fn()}
        onSaveEndpoint={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(screen.getByText("Ready · Installed on this device")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Install" })).not.toBeInTheDocument();
    expect(screen.getByText("Installed")).toBeInTheDocument();
  });

  it("rejects non-loopback endpoints under Advanced", () => {
    const onSaveEndpoint = vi.fn();
    render(
      <SettingsView
        settings={{
          retainAudioByDefault: true,
          theme: "system",
          activeProfile: "lite",
          loopbackEndpoint: null,
          sttLanguage: "auto",
        }}
        probe={null}
        onUpdateSettings={vi.fn()}
        onSaveEndpoint={onSaveEndpoint}
      />,
    );

    fireEvent.click(screen.getByText("Advanced"));
    const endpointInput = screen.getByLabelText("Custom loopback endpoint (Ollama)");
    fireEvent.change(endpointInput, {
      target: { value: "https://api.openai.com/v1" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(endpointInput).toHaveAttribute("aria-invalid", "true");
    expect(endpointInput).toHaveFocus();
    expect(screen.getByRole("alert")).toHaveTextContent(/loopback/i);
    expect(onSaveEndpoint).not.toHaveBeenCalled();
  });

  it("shows live download progress bar, MB/s speed, and Cancel button while installing", () => {
    const onCancelInstall = vi.fn();
    render(
      <SettingsView
        settings={{
          retainAudioByDefault: true,
          theme: "system",
          activeProfile: "balanced",
          loopbackEndpoint: null,
          sttLanguage: "auto",
        }}
        probe={null}
        profilePacks={[
          {
            profile: "balanced",
            sttInstalled: true,
            llmInstalled: false,
            embeddingInstalled: false,
            fullyInstalled: false,
            totalSizeMb: 3479,
            missingSizeMb: 1318,
          },
        ]}
        isInstallingModel={true}
        installProgress={{
          target: "profile:balanced",
          stage: "downloading",
          message: "Downloading notes & Q&A model...",
          downloadedBytes: 1_095_216_660,
          totalBytes: 2_104_932_768,
          percent: 52,
          speedMbps: 4.1,
        }}
        onUpdateSettings={vi.fn()}
        onInstallProfile={vi.fn()}
        onCancelInstall={onCancelInstall}
        onSaveEndpoint={vi.fn()}
      />,
    );

    const bar = screen.getByRole("progressbar", { name: "Model download progress" });
    expect(bar).toHaveAttribute("aria-valuenow", "52");
    expect(screen.getByRole("status")).toHaveTextContent("1.02 GB / 1.96 GB (52%) · 4.1 MB/s");

    expect(screen.getByRole("button", { name: /Lite/i })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancelInstall).toHaveBeenCalledTimes(1);
  });

  it("shows Install button for an uninstalled mode even when another mode is already installed", () => {
    render(
      <SettingsView
        settings={{
          retainAudioByDefault: true,
          theme: "system",
          activeProfile: "lite",
          loopbackEndpoint: null,
          sttLanguage: "auto",
        }}
        probe={null}
        profilePacks={[
          {
            profile: "lite",
            sttInstalled: true,
            llmInstalled: false,
            embeddingInstalled: false,
            fullyInstalled: false,
            totalSizeMb: 1682,
            missingSizeMb: 1541,
          },
          {
            profile: "balanced",
            sttInstalled: true,
            llmInstalled: true,
            embeddingInstalled: true,
            fullyInstalled: true,
            totalSizeMb: 2970,
            missingSizeMb: 0,
          },
        ]}
        runtimeStatus={{
          activeProfile: "lite",
          activeBackend: "llama-cpp:qwen2.5-3b-instruct-q4_k_m.gguf",
          sttReady: true,
          llmReady: true,
          embedderReady: false,
          schedulerDepth: 0,
          scheduler: { p0: 0, p1: 0, p2: 0, p3: 0, total: 0 },
        }}
        onUpdateSettings={vi.fn()}
        onInstallProfile={vi.fn()}
        onSaveEndpoint={vi.fn()}
      />,
    );

    expect(screen.queryByText("Ready · Installed on this device")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Install" })).toBeInTheDocument();
    expect(
      screen.getByText("Using installed fallback models until this mode is downloaded."),
    ).toBeInTheDocument();
  });

  it("prompts to download only the embedding model on v0.3.0 upgrades without fallback warning", () => {
    render(
      <SettingsView
        settings={{
          retainAudioByDefault: true,
          theme: "system",
          activeProfile: "balanced",
          loopbackEndpoint: null,
          sttLanguage: "auto",
        }}
        probe={null}
        profilePacks={[
          {
            profile: "balanced",
            sttInstalled: true,
            llmInstalled: true,
            embeddingInstalled: false,
            fullyInstalled: false,
            totalSizeMb: 3479,
            missingSizeMb: 318,
          },
        ]}
        runtimeStatus={{
          activeProfile: "balanced",
          activeBackend: "llama-cpp:Qwen3.5-4B-Q4_K_M.gguf",
          sttReady: true,
          llmReady: true,
          embedderReady: false,
          schedulerDepth: 0,
          scheduler: { p0: 0, p1: 0, p2: 0, p3: 0, total: 0 },
        }}
        onUpdateSettings={vi.fn()}
        onInstallProfile={vi.fn()}
        onSaveEndpoint={vi.fn()}
      />,
    );

    expect(screen.queryByText("Ready · Installed on this device")).not.toBeInTheDocument();
    expect(screen.queryByText("Installed")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Install" })).toBeInTheDocument();
    expect(screen.getByText(/embedding model needed \(speech & notes installed\)/i)).toBeInTheDocument();
    expect(
      screen.queryByText("Using installed fallback models until this mode is downloaded."),
    ).not.toBeInTheDocument();
  });

  it("prompts to download only the 38 MB tinyasr speech bundle on v0.4.0 upgrades with Whisper fallback", () => {
    render(
      <SettingsView
        settings={{
          retainAudioByDefault: true,
          theme: "system",
          activeProfile: "balanced",
          loopbackEndpoint: null,
          sttLanguage: "auto",
        }}
        probe={null}
        profilePacks={[
          {
            profile: "balanced",
            sttInstalled: false,
            llmInstalled: true,
            embeddingInstalled: true,
            fullyInstalled: false,
            totalSizeMb: 2970,
            missingSizeMb: 38,
          },
        ]}
        runtimeStatus={{
          activeProfile: "balanced",
          activeBackend: "llama-cpp:Qwen3.5-4B-Q4_K_M.gguf",
          sttReady: true,
          llmReady: true,
          embedderReady: true,
          schedulerDepth: 0,
          scheduler: { p0: 0, p1: 0, p2: 0, p3: 0, total: 0 },
        }}
        onUpdateSettings={vi.fn()}
        onInstallProfile={vi.fn()}
        onSaveEndpoint={vi.fn()}
      />,
    );

    expect(screen.queryByText("Ready · Installed on this device")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Install" })).toBeInTheDocument();
    expect(screen.getByText(/~38 MB remaining · speech model needed \(notes & embedding installed\)/i)).toBeInTheDocument();
    expect(
      screen.getByText("Using installed fallback models until this mode is downloaded."),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        "Khairn works offline. The internet is only used when you click Install here to download local model files.",
      ),
    ).toBeInTheDocument();
  });

  it("toggles Auto-record, Ask mode, grace slider, watched apps, custom process, suppression, and mic meter", () => {
    const onUpdateSettings = vi.fn();
    const onUnsuppressApp = vi.fn();

    render(
      <SettingsView
        settings={{
          retainAudioByDefault: true,
          theme: "light",
          activeProfile: "balanced",
          loopbackEndpoint: null,
          autoRecordEnabled: true,
          autoRecordMode: "ask",
          autoRecordGraceSecs: 20,
          followDeviceSwitches: true,
          suppressedApps: ["slack"],
        }}
        probe={null}
        micMeterRms={0.25}
        onUpdateSettings={onUpdateSettings}
        onUnsuppressApp={onUnsuppressApp}
        onSaveEndpoint={vi.fn()}
      />,
    );

    expect(screen.getByText("Watching")).toBeInTheDocument();
    expect(screen.getByText("3 active")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("switch", { name: "Auto-record meetings" }));
    expect(onUpdateSettings).toHaveBeenCalledWith({ autoRecordEnabled: false });

    fireEvent.click(screen.getByRole("switch", { name: "Ask before recording" }));
    expect(onUpdateSettings).toHaveBeenCalledWith({ autoRecordMode: "auto" });

    fireEvent.click(screen.getByRole("radio", { name: "30s" }));
    expect(onUpdateSettings).toHaveBeenCalledWith({ autoRecordGraceSecs: 30 });

    fireEvent.click(screen.getByRole("switch", { name: "Watch Discord" }));
    expect(onUpdateSettings).toHaveBeenCalledWith(
      expect.objectContaining({
        watchedApps: expect.arrayContaining([
          expect.objectContaining({ id: "discord", enabled: true }),
        ]),
      }),
    );

    fireEvent.click(screen.getByRole("button", { name: "+ Add process" }));
    fireEvent.change(screen.getByLabelText("Process or app name"), {
      target: { value: "Element Call" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(onUpdateSettings).toHaveBeenCalledWith(
      expect.objectContaining({
        watchedApps: expect.arrayContaining([
          expect.objectContaining({ id: "element-call", label: "Element Call", isCustom: true }),
        ]),
      }),
    );

    fireEvent.click(screen.getByRole("button", { name: "Re-enable slack" }));
    expect(onUnsuppressApp).toHaveBeenCalledWith("slack");

    fireEvent.click(screen.getByRole("switch", { name: "Follow device switches" }));
    expect(onUpdateSettings).toHaveBeenCalledWith({ followDeviceSwitches: false });

    const meter = screen.getByRole("meter", { name: "Live microphone level" });
    expect(meter).toHaveAttribute("aria-valuenow", "25");
    expect(meter.querySelectorAll('[data-lit="true"]').length).toBeGreaterThan(0);
  });

  it("renders Calendar settings, rejects non-loopback URLs, and toggles speaker separation", () => {
    const onUpdateSettings = vi.fn();
    render(
      <SettingsView
        settings={{
          retainAudioByDefault: true,
          theme: "system",
          activeProfile: "balanced",
          loopbackEndpoint: null,
          calendarEnabled: true,
          calendarAutoTitle: true,
          calendarSources: [],
          diarizationEnabled: true,
        }}
        probe={{
          os: "macos",
          arch: "aarch64",
          logicalCpus: 8,
          recommendedProfile: "balanced",
        }}
        macosCalendarPermission="notDetermined"
        onConnectMacosCalendar={vi.fn()}
        onUpdateSettings={onUpdateSettings}
        onSaveEndpoint={vi.fn()}
      />,
    );

    expect(screen.getByRole("button", { name: "Connect macOS Calendar" })).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Local calendar loopback URL"), {
      target: { value: "https://caldav.icloud.com/personal.ics" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(screen.getByRole("alert")).toHaveTextContent("127.0.0.1");

    fireEvent.click(screen.getByRole("switch", { name: "Separate remote speakers" }));
    expect(onUpdateSettings).toHaveBeenCalledWith({ diarizationEnabled: false });
  });
});
