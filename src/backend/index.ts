import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { browserBackend } from "./browser";

export interface Platform {
  os: string;
  dataDir: string;
  version: string;
}
export type Reach = "open" | "port-closed" | "no-answer" | "unknown-name";
export interface Failure {
  code: string;
  detail: string;
}

/** Everything the interface may ask of the computer. */
export interface Backend {
  platform(): Promise<Platform>;
  loadState(backup: boolean): Promise<string | null>;
  saveState(text: string): Promise<void>;
  keepCopy(): Promise<string>;
  programsFound(programs: string[]): Promise<boolean[]>;
  launchShortcut(id: string): Promise<void>;
  openProject(id: string, inEditor: boolean): Promise<void>;
  checkDevice(id: string): Promise<Reach>;
  exportProfiles(text: string): Promise<string | null>;
  importProfiles(): Promise<string | null>;
  pickFolder(): Promise<string | null>;
  pickProgram(): Promise<string | null>;
  setTheme(mode: "system" | "light" | "dark"): Promise<void>;
  /** Runs before the window closes. */
  onClose(finish: () => Promise<void>): void;
}

const tauriBackend: Backend = {
  platform: () => invoke("platform"),
  loadState: (backup) => invoke("load_state", { backup }),
  saveState: (text) => invoke("save_state", { text }),
  keepCopy: () => invoke("keep_copy"),
  programsFound: (programs) => invoke("programs_found", { programs }),
  launchShortcut: (id) => invoke("launch_shortcut", { id }),
  openProject: (id, inEditor) => invoke("open_project", { id, inEditor }),
  checkDevice: (id) => invoke("check_device", { id }),
  exportProfiles: (text) => invoke("export_profiles", { text }),
  importProfiles: () => invoke("import_profiles"),
  pickFolder: () => invoke("pick_folder"),
  pickProgram: () => invoke("pick_program"),
  setTheme: (mode) => getCurrentWindow().setTheme(mode === "system" ? null : mode),
  onClose: (finish) => void getCurrentWindow().onCloseRequested(finish),
};

export const createBackend = (): Backend => (isTauri() ? tauriBackend : browserBackend());

const MESSAGES: Record<string, (detail: string) => string> = {
  "program-missing": (d) => `Couldn't find ${d}. Install it, or edit the shortcut and choose where it is.`,
  "start-failed": (d) => `The application didn't start. ${d}`,
  "folder-missing": (d) => (d ? `Couldn't find ${d} on this computer. It may be on another device, or was moved.` : "This project has no folder yet. Edit it to choose one."),
  "no-editor": () => "No editor is set. Choose one in Settings.",
  "no-address": () => "This device has no address yet. Edit it to add one.",
  "bad-address": () => "The device's address isn't valid. Edit it to correct it.",
  "not-saved": () => "This item hasn't been saved yet. Try again in a moment.",
  "load-failed": (d) => `Couldn't read your data. ${d}`,
  "save-failed": (d) => `Couldn't save your changes. ${d}`,
  "newer-data": () => "A newer version of this app saved your data. Update the app to make changes.",
  "import-failed": (d) => `Couldn't open the file. ${d}`,
  "import-too-big": () => "This file is over 5 MB, so it isn't a profile file.",
  "import-not-text": () => "This file isn't a text file, so it isn't a profile file.",
  "browser-only": () => "This works only in the installed app, not in a browser preview.",
};

export function explain(problem: unknown): string {
  const { code, detail = "" } = (problem ?? {}) as Partial<Failure>;
  const message = code ? MESSAGES[code] : undefined;
  return message ? message(detail) : `Something unexpected went wrong. ${detail || String(problem)}`;
}
