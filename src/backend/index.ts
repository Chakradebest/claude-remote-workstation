import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { browserBackend } from "./browser";
import type { RemoteBackend, RemoteState, TerminalNews } from "./remote";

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
  remote: RemoteBackend;
  /** Runs before the window closes. */
  onClose(finish: () => Promise<void>): void;
}

const tauriRemote: RemoteBackend = {
  state: () => invoke("remote_state"),
  onChange: (listener) => void listen<RemoteState>("remote", (event) => listener(event.payload)),
  search: (ethernet, wifi) => invoke("remote_search", { ethernet, wifi }),
  pair: (key, code, deviceId) => invoke("remote_pair", { key, code, deviceId }),
  unpair: (deviceId) => invoke("remote_unpair", { deviceId }),
  ask: (deviceId, request) => invoke("remote_ask", { deviceId, request }),
  diagnose: (deviceId) => invoke("remote_diagnose", { deviceId }),
  upload: (deviceId, folder) => invoke("remote_upload", { deviceId, folder }),
  download: (deviceId, path, size, modified) => invoke("remote_download", { deviceId, path, size, modified }),
  stopTransfer: (id) => invoke("transfer_stop", { id }),
  repeatTransfer: (id, replace) => invoke("transfer_repeat", { id, replace }),
  clearTransfers: () => invoke("transfers_clear"),
  openTerminal: (deviceId, size, listener) => invoke("terminal_open", { deviceId, size, window: new Channel<TerminalNews>(listener) }),
  writeTerminal: (id, text) => invoke("terminal_write", { id, text }),
  resizeTerminal: (id, size) => invoke("terminal_resize", { id, size }),
  closeTerminal: (id) => invoke("terminal_close", { id }),
};

const tauriBackend: Backend = {
  remote: tauriRemote,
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
  "wrong-code": () => "That code isn't right. Check the code on the device and try again.",
  "no-code": () => "The device isn't showing a code. On it, open Workstation Agent from the menu and choose a new pairing code.",
  "not-paired": () => "This device isn't paired with this computer. Connect it again.",
  "not-connected": () => "The device isn't connected right now.",
  "connection-lost": () => "The connection broke. It is being made again.",
  "other-device": () => "Another device answered at this address, so the connection was refused.",
  "paired-elsewhere": () => "This device is already connected to another profile. Disconnect it there first.",
  "key-unreadable": (d) => `This computer's own key couldn't be read, so connections are off. ${d}`,
  "outside-home": () => "Only the user's home folder can be opened here. For other places, use the terminal.",
  "not-found": () => "This file or folder doesn't exist any more.",
  "not-allowed": (d) => `The device doesn't allow this. ${d}`,
  "not-a-file": () => "This isn't a normal file.",
  "bad-name": () => "This name can't be used.",
  exists: () => "Something with this name already exists.",
  "no-space": () => "The device doesn't have enough free space.",
  changed: () => "The file changed on the device. Open the folder again, then download it.",
  damaged: () => "The file arrived damaged and was thrown away. Try again.",
  "local-file": () => "The file on this computer couldn't be read or written.",
  "local-space": () => "This computer doesn't have enough free space.",
  "terminal-ended": () => "This terminal has ended. Open a new one.",
  "too-many-terminals": () => "The device already runs six terminals. Close one first.",
  failed: (d) => `That didn't work. ${d}`,
  "browser-only": () => "This works only in the installed app, not in a browser preview.",
};

export function explain(problem: unknown): string {
  const { code, detail = "" } = (problem ?? {}) as Partial<Failure>;
  const message = code ? MESSAGES[code] : undefined;
  return message ? message(detail) : `Something unexpected went wrong. ${detail || String(problem)}`;
}
