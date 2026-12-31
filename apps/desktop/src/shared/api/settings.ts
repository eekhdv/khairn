import { callIpc, subscribeIpc } from "./client";
import type {
  AutoRecordMode,
  CalendarSourceConfig,
  HardwareProfile,
  HardwareProfileProbe,
  ImportedModelResponse,
  InstalledModel,
  ModelInstallProgress,
  ModelInstallResponse,
  ModelInstallTarget,
  ProfilePackStatus,
  RuntimeStatus,
  SttLanguage,
  ThemePreference,
  UserSettings,
  WatchedAppRule,
} from "./types";

let fallbackSettings: UserSettings = {
  retainAudioByDefault: true,
  theme: "system",
  activeProfile: "balanced",
  loopbackEndpoint: null,
  sttLanguage: "auto",
  openQuickNotesOnRecord: true,
  autoRecordEnabled: false,
  autoRecordMode: "ask",
  autoRecordGraceSecs: 20,
  watchedApps: [
    { id: "zoom", label: "Zoom", enabled: true, isCustom: false },
    { id: "browser", label: "Browser calls", enabled: true, isCustom: false },
    { id: "teams", label: "Teams", enabled: true, isCustom: false },
    { id: "slack", label: "Slack", enabled: true, isCustom: false },
    { id: "discord", label: "Discord", enabled: false, isCustom: false },
  ],
  suppressedApps: [],
  followDeviceSwitches: true,
  calendarEnabled: false,
  calendarAutoTitle: true,
  calendarSources: [],
  diarizationEnabled: true,
};

function buildFallbackStatus(): RuntimeStatus {
  const activeBackend = fallbackSettings.loopbackEndpoint
    ? `ollama:${fallbackSettings.activeProfile}`
    : "mock-local";
  return {
    activeProfile: fallbackSettings.activeProfile,
    activeBackend,
    sttReady: true,
    llmReady: Boolean(fallbackSettings.loopbackEndpoint),
    embedderReady: Boolean(fallbackSettings.loopbackEndpoint),
    schedulerDepth: 0,
    scheduler: { p0: 0, p1: 0, p2: 0, p3: 0, total: 0 },
  };
}

export async function getSettings(): Promise<UserSettings> {
  return callIpc<UserSettings>("settings_get", undefined, () => ({ ...fallbackSettings }));
}

export async function updateSettings(input: {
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
      totalMemoryMb: 0,
      gpuVendor: null,
      acceleration: "cpu",
      recommendedProfile: "balanced",
    }),
  );
}

export async function listInstalledModels(): Promise<InstalledModel[]> {
  return callIpc<InstalledModel[]>("models_list", undefined, () => []);
}

export async function getProfilePacks(): Promise<ProfilePackStatus[]> {
  return callIpc<ProfilePackStatus[]>("models_get_packs", undefined, () => [
    {
      profile: "lite",
      sttInstalled: false,
      llmInstalled: false,
      embeddingInstalled: false,
      diarizerInstalled: false,
      fullyInstalled: false,
      totalSizeMb: 1707,
      missingSizeMb: 1707,
    },
    {
      profile: "balanced",
      sttInstalled: false,
      llmInstalled: false,
      embeddingInstalled: false,
      diarizerInstalled: false,
      fullyInstalled: false,
      totalSizeMb: 3504,
      missingSizeMb: 3504,
    },
    {
      profile: "pro",
      sttInstalled: false,
      llmInstalled: false,
      embeddingInstalled: false,
      diarizerInstalled: false,
      fullyInstalled: false,
      totalSizeMb: 5972,
      missingSizeMb: 5972,
    },
  ]);
}

export async function getModelsStatus(): Promise<RuntimeStatus> {
  return callIpc<RuntimeStatus>("models_get_status", undefined, buildFallbackStatus);
}

export async function selectHardwareProfile(profile: HardwareProfile): Promise<UserSettings> {
  return callIpc<UserSettings>(
    "models_select_profile",
    { input: { profile } },
    () => {
      fallbackSettings = { ...fallbackSettings, activeProfile: profile };
      return { ...fallbackSettings };
    },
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

export function onModelsStatus(handler: (status: RuntimeStatus) => void) {
  return subscribeIpc("khairn://models/status", handler);
}

export async function openModelsFolder(): Promise<{ opened: boolean }> {
  return callIpc<{ opened: boolean }>("models_open_folder", undefined, () => ({ opened: true }));
}

export async function importLocalModelFile(): Promise<ImportedModelResponse> {
  return callIpc<ImportedModelResponse>(
    "models_import_local_file",
    undefined,
    () => ({ imported: false, filename: null, models: [] }),
  );
}

export async function installProfileModels(
  profile: HardwareProfile,
): Promise<ModelInstallResponse> {
  return callIpc<ModelInstallResponse>(
    "models_install_profile",
    { input: { profile } },
    () => ({
      installed: true,
      target: `profile:${profile}`,
      message: "Local speech, notes, and embedding models are ready.",
      installedPath: null,
    }),
  );
}

export async function installLocalModel(
  target: ModelInstallTarget,
): Promise<ModelInstallResponse> {
  return callIpc<ModelInstallResponse>(
    "models_install_local",
    { input: { target } },
    () => ({
      installed: true,
      target,
      message: `Simulated install completed for ${target}.`,
      installedPath: null,
    }),
  );
}

export async function cancelModelInstall(): Promise<{ cancelled: boolean }> {
  return callIpc<{ cancelled: boolean }>(
    "models_cancel_install",
    undefined,
    () => ({ cancelled: true }),
  );
}

export function onModelInstallProgress(handler: (progress: ModelInstallProgress) => void) {
  return subscribeIpc("khairn://models/install-progress", handler);
}
