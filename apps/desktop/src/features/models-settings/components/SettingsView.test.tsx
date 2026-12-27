import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { SettingsView } from "./SettingsView";

describe("SettingsView", () => {
  it("allows selecting hardware profile, applying recommended profile, listing models, and rejecting non-loopback endpoint", () => {
    const onSelectProfile = vi.fn();
    const onSaveEndpoint = vi.fn();

    render(
      <SettingsView
        settings={{
          retainAudioByDefault: true,
          theme: "system",
          activeProfile: "balanced",
          loopbackEndpoint: null,
        }}
        probe={{
          os: "linux",
          arch: "x86_64",
          logicalCpus: 12,
          totalMemoryMb: 32768,
          gpuVendor: "NVIDIA",
          acceleration: "cuda",
          recommendedProfile: "pro",
        }}
        runtimeStatus={{
          activeProfile: "balanced",
          activeBackend: "mock-local",
          sttReady: true,
          llmReady: true,
          embedderReady: true,
          schedulerDepth: 0,
          scheduler: { p0: 0, p1: 0, p2: 0, p3: 0, total: 0 },
        }}
        installedModels={[
          {
            id: "gemma-4-e4b-it.litertlm",
            runtime: "litert-lm",
            role: "llm",
            path: "/home/dev/.local/share/khairn/models/gemma-4-e4b-it.litertlm",
            sizeBytes: 2_684_354_560,
            blake3Prefix: "abcdef0123456789",
          },
        ]}
        onUpdateSettings={vi.fn()}
        onSelectProfile={onSelectProfile}
        onSaveEndpoint={onSaveEndpoint}
      />,
    );

    expect(screen.getByText(/mock-local/)).toBeInTheDocument();
    expect(screen.getByText("gemma-4-e4b-it.litertlm")).toBeInTheDocument();
    expect(screen.getByText(/NVIDIA cuda/)).toBeInTheDocument();
    expect(screen.queryByText(/Local speech-to-text is not set up yet/i)).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Use recommended" }));
    expect(onSelectProfile).toHaveBeenCalledWith("pro");

    fireEvent.change(screen.getByLabelText("Hardware profile"), { target: { value: "pro" } });
    expect(onSelectProfile).toHaveBeenCalledWith("pro");

    fireEvent.change(screen.getByLabelText("Loopback endpoint"), {
      target: { value: "https://api.openai.com/v1" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/loopback/i);
    expect(onSaveEndpoint).not.toHaveBeenCalled();
  });

  it("shows local model install actions and progress when STT is not installed", () => {
    const onInstallModel = vi.fn();
    const onImportModel = vi.fn();
    const onOpenModelsFolder = vi.fn();

    render(
      <SettingsView
        settings={{
          retainAudioByDefault: true,
          theme: "system",
          activeProfile: "lite",
          loopbackEndpoint: null,
        }}
        probe={null}
        runtimeStatus={{
          activeProfile: "lite",
          activeBackend: "mock-local",
          sttReady: false,
          llmReady: true,
          embedderReady: true,
          schedulerDepth: 0,
          scheduler: { p0: 0, p1: 0, p2: 0, p3: 0, total: 0 },
        }}
        installProgress={{
          target: "whisperBase",
          stage: "downloading",
          message: "Downloading ggml-base.bin...",
        }}
        onUpdateSettings={vi.fn()}
        onSaveEndpoint={vi.fn()}
        onInstallModel={onInstallModel}
        onImportModel={onImportModel}
        onOpenModelsFolder={onOpenModelsFolder}
      />,
    );

    expect(screen.getByText(/Local speech-to-text is not set up yet/i)).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Downloading ggml-base.bin...");

    fireEvent.click(screen.getByRole("button", { name: "Install Whisper Base (~148 MB)" }));
    expect(onInstallModel).toHaveBeenCalledWith("whisperBase");

    fireEvent.click(screen.getByRole("button", { name: "Import local model..." }));
    expect(onImportModel).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Open models folder" }));
    expect(onOpenModelsFolder).toHaveBeenCalledTimes(1);
  });
});
