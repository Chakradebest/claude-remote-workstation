import { MAX_ACTIVITY, SCHEMA_VERSION, defaultSettings, type Activity, type Settings, type Workstation } from "./model";
import { checkDevice, checkProject, checkShortcut, isRecord, type Checked } from "./validate";

export type Loaded =
  | { ok: true; data: Workstation; dropped: number }
  | { ok: false; reason: "damaged" | "newer" };

/** Steps from each old version to the next: `1: (data) => ({ ...data, newField: [] })`. */
const migrations: Record<number, (data: Record<string, unknown>) => Record<string, unknown>> = {};

/** Reads the saved file, upgrades older versions and fills in settings added since. */
export function readStored(text: string): Loaded {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return { ok: false, reason: "damaged" };
  }
  if (!isRecord(raw) || typeof raw.schemaVersion !== "number") return { ok: false, reason: "damaged" };
  // Saving would lose what the newer version added.
  if (raw.schemaVersion > SCHEMA_VERSION) return { ok: false, reason: "newer" };
  for (let version = raw.schemaVersion; version < SCHEMA_VERSION; version++) raw = migrations[version]?.(raw as Record<string, unknown>) ?? raw;
  const data = raw as Record<string, unknown>;

  let dropped = 0;
  const all = <T>(items: unknown, check: (item: unknown) => Checked<T>): T[] => {
    if (!Array.isArray(items)) {
      if (items !== undefined) dropped++;
      return [];
    }
    return items.flatMap((item) => {
      const result = check(item);
      if (result.ok) return [result.value];
      dropped++;
      return [];
    });
  };
  const devices = all(data.devices, checkDevice);
  const known = new Set(devices.map((device) => device.id));
  const link = <T extends { deviceId: string | null }>(item: T): T =>
    item.deviceId && !known.has(item.deviceId) ? { ...item, deviceId: null } : item;
  const settings = readSettings(data.settings);
  if (settings.thisDeviceId && !known.has(settings.thisDeviceId)) settings.thisDeviceId = null;
  return {
    ok: true,
    dropped,
    data: {
      schemaVersion: SCHEMA_VERSION,
      settings,
      devices,
      projects: all(data.projects, checkProject).map(link),
      shortcuts: all(data.shortcuts, checkShortcut).map(link),
      activity: (Array.isArray(data.activity) ? data.activity : []).filter(isActivity).slice(0, MAX_ACTIVITY),
    },
  };
}

function readSettings(raw: unknown): Settings {
  const settings = defaultSettings();
  if (!isRecord(raw)) return settings;
  const { mode, surface, theme, editor, thisDeviceId } = raw;
  if (mode === "system" || mode === "light" || mode === "dark") settings.mode = mode;
  if (surface === "auto" || surface === "glass" || surface === "solid") settings.surface = surface;
  if (typeof theme === "string") settings.theme = theme;
  if (typeof editor === "string") settings.editor = editor;
  if (typeof thisDeviceId === "string") settings.thisDeviceId = thisDeviceId;
  if (typeof raw.searchEthernet === "boolean") settings.searchEthernet = raw.searchEthernet;
  if (typeof raw.searchWifi === "boolean") settings.searchWifi = raw.searchWifi;
  return settings;
}

const isActivity = (item: unknown): item is Activity =>
  isRecord(item) && typeof item.id === "string" && typeof item.text === "string" &&
  typeof item.at === "string" && !Number.isNaN(Date.parse(item.at));
