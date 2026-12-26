import { callIpc } from "./client";
import type { HardwareProfileProbe, ThemePreference, UserSettings } from "./types";

let fallbackSettings: UserSettings = {
  retainAudioByDefault: true,
  theme: "system",
  activeProfile: "balanced",
  loopbackEndpoint: null,
};

export async function getSettings(): Promise<UserSettings> {
  return callIpc<UserSettings>("settings_get", undefined, () => ({ ...fallbackSettings }));
}

export async function updateSettings(input: {
  retainAudioByDefault?: boolean;
  theme?: ThemePreference;
}): Promise<UserSettings> {
  return callIpc<UserSettings>(
    "settings_update",
    { input },
    () => {
      fallbackSettings = { ...fallbackSettings, ...input };
      return { ...fallbackSettings };
    },
  );
}

export async function getHardwareProbe(): Promise<HardwareProfileProbe> {
  return callIpc<HardwareProfileProbe>(
    "models_get_hardware_probe",
    undefined,
    () => ({
      os: "browser-dev",
      arch: "unknown",
      logicalCpus: 4,
      recommendedProfile: "balanced",
    }),
  );
}

export async function setLoopbackEndpoint(url: string | null): Promise<UserSettings> {
  return callIpc<UserSettings>(
    "models_set_loopback_endpoint",
    { input: { url } },
    () => {
      fallbackSettings = { ...fallbackSettings, loopbackEndpoint: url };
      return { ...fallbackSettings };
    },
  );
}
