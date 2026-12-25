/** The saved data. Raise SCHEMA_VERSION and add a step in stored.ts when its shape changes. */
export const SCHEMA_VERSION = 1;

export const DEVICE_KINDS = {
  desktop: "Desktop PC",
  laptop: "Laptop",
  chromebook: "Chromebook",
  stick: "TV stick",
  phone: "Phone",
  router: "Router",
  server: "Server",
  other: "Other",
} as const;
export type DeviceKind = keyof typeof DEVICE_KINDS;

export interface Hardware {
  model: string;
  architecture: string;
  ram: string;
  storage: string;
  accessories: string[];
  notes: string;
}

export interface Device {
  id: string;
  name: string;
  kind: DeviceKind;
  os: string;
  description: string;
  /** Host name or IP address. Empty when the device can't be checked. */
  address: string;
  /** The port a connection check tries. */
  port: number;
  favorite: boolean;
  hardware: Hardware;
  updatedAt: string;
}

export interface Task {
  id: string;
  text: string;
  done: boolean;
}

export interface Project {
  id: string;
  name: string;
  description: string;
  deviceId: string | null;
  folder: string;
  stage: "active" | "planned";
  notes: string;
  tasks: Task[];
  updatedAt: string;
}

export interface Shortcut {
  id: string;
  name: string;
  program: string;
  args: string[];
  deviceId: string | null;
}

export interface Activity {
  id: string;
  at: string;
  text: string;
  deviceId: string | null;
  projectId: string | null;
}

export interface Settings {
  mode: "system" | "light" | "dark";
  theme: string;
  surface: "auto" | "glass" | "solid";
  /** Program that opens project folders, such as "code". */
  editor: string;
  thisDeviceId: string | null;
  /** Where devices may be looked for. */
  searchEthernet: boolean;
  searchWifi: boolean;
}

export interface Workstation {
  schemaVersion: number;
  settings: Settings;
  devices: Device[];
  projects: Project[];
  shortcuts: Shortcut[];
  activity: Activity[];
}

export const MAX_ACTIVITY = 200;

export const newId = () => crypto.randomUUID();

export const emptyHardware = (): Hardware => ({
  model: "", architecture: "", ram: "", storage: "", accessories: [], notes: "",
});

export const defaultSettings = (): Settings => ({
  mode: "system", theme: "fjord", surface: "auto", editor: "code", thisDeviceId: null, searchEthernet: true, searchWifi: true,
});

/** What a new installation starts with. Unknown hardware stays blank instead of being guessed. */
export function starterData(os: string, now = new Date().toISOString()): Workstation {
  const device = (id: string, name: string, kind: DeviceKind, system: string, description: string, notes = ""): Device => ({
    id, name, kind, os: system, description, address: "", port: 22, favorite: false,
    hardware: { ...emptyHardware(), notes }, updatedAt: now,
  });
  const project = (id: string, name: string, deviceId: string | null, description: string): Project => ({
    id, name, description, deviceId, folder: "", stage: "planned", notes: "", tasks: [], updatedAt: now,
  });
  return {
    schemaVersion: SCHEMA_VERSION,
    settings: { ...defaultSettings(), thisDeviceId: os === "windows" ? "main-pc" : null },
    devices: [
      device("main-pc", "Main PC", "desktop", "Windows 11", "Where Claude Code runs."),
      device("lubuntu-chromebook", "Lubuntu Chromebook", "chromebook", "Lubuntu", "Development workstation and hardware hub.",
        "Planned: universal hardware hub."),
      device("fire-tv-stick", "Fire TV Stick", "stick", "Fire OS", "First generation. Placeholder until its details are recorded.",
        "Planned: Fire TV Experience."),
    ],
    projects: [
      project("chromebook-hub", "Chromebook Universal Hardware Hub", "lubuntu-chromebook", "Turn the Chromebook into a hub for connected hardware."),
      project("fire-tv", "Fire TV Experience", "fire-tv-stick", "An interface for the Fire TV Stick."),
      project("routers", "Router project profiles", null, "Notes and settings for router projects."),
      project("blender-vfx", "Blender VFX Studio", "main-pc", "Tools for visual effects work in Blender."),
      project("redmi-note-8-pro", "Redmi Note 8 Pro project profiles", null, "Projects for the Redmi Note 8 Pro."),
    ],
    shortcuts: [],
    activity: [],
  };
}
