import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { SettingsView } from "./SettingsView";

describe("SettingsView", () => {
  it("allows selecting hardware profile and rejects non-loopback endpoint", () => {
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
        onUpdateSettings={vi.fn()}
        onSelectProfile={onSelectProfile}
        onSaveEndpoint={onSaveEndpoint}
      />,
    );

    expect(screen.getByText(/mock-local/)).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Hardware profile"), { target: { value: "pro" } });
    expect(onSelectProfile).toHaveBeenCalledWith("pro");

    fireEvent.change(screen.getByLabelText("Loopback endpoint"), {
      target: { value: "https://api.openai.com/v1" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/loopback/i);
    expect(onSaveEndpoint).not.toHaveBeenCalled();
  });
});
