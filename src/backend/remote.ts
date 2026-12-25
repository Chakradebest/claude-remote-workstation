/** Connections to paired devices, as the Rust side reports them. */
export interface Port {
  index: number;
  kind: "ethernet" | "wifi";
  name: string;
  hardware: string;
  up: boolean;
}
export interface Stats {
  cpu: number;
  memoryUsed: number;
  memoryTotal: number;
  diskUsed: number;
  diskTotal: number;
  uptime: number;
  temperature: number | null;
  battery: number | null;
  charging: boolean;
  agentMemory: number;
}
export interface Link {
  phase: "searching" | "connecting" | "connected" | "reconnecting" | "removed";
  name: string;
  key: string;
  version: string;
  via: Port | null;
  address: string | null;
  stats: Stats | null;
}
export interface FoundDevice {
  key: string;
  name: string;
  version: string;
  kinds: Port["kind"][];
  pairedTo: string | null;
}
export interface Transfer {
  id: number;
  deviceId: string;
  name: string;
  upload: boolean;
  at: number;
  size: number;
  state: "running" | "waiting" | "done" | "stopped" | "exists" | "failed";
  code: string;
  saved: string;
}
export interface RemoteState {
  problem: string | null;
  ports: Port[];
  found: FoundDevice[];
  links: Record<string, Link>;
  transfers: Transfer[];
}
export const noRemote = (): RemoteState => ({ problem: null, ports: [], found: [], links: {}, transfers: [] });

export interface Entry {
  name: string;
  folder: boolean;
  size: number;
  modified: number;
}
export interface Info {
  model: string;
  os: string;
  kernel: string;
  architecture: string;
  cpu: string;
  memory: string;
  storage: string;
  home: string;
  clock: number;
  services: { name: string; state: string }[];
  ports: string[];
}
export type Ask =
  | { ask: "info" } | { ask: "history" } | { ask: "restart-agent" } | { ask: "reboot" }
  | { ask: "list"; path: string } | { ask: "make-folder"; path: string };
export type Reply =
  | { reply: "done" }
  | ({ reply: "info" } & Info)
  | { reply: "list"; path: string; parent: string | null; entries: Entry[]; cut: boolean }
  | { reply: "history"; lines: string[] }
  | { reply: "problem"; code: string; detail: string };
export interface Step {
  step: "network" | "search" | "agent" | "connection" | "identity" | "paired";
  ok: boolean;
  detail: string;
}
export interface TerminalSize {
  rows: number;
  cols: number;
}
export type TerminalNews = ArrayBuffer | { state: "ready" } | { state: "waiting" } | { state: "ended"; code: string };

export interface RemoteBackend {
  state(): Promise<RemoteState>;
  onChange(listener: (state: RemoteState) => void): void;
  search(ethernet: boolean, wifi: boolean): Promise<void>;
  pair(key: string, code: string, deviceId: string): Promise<Reply>;
  unpair(deviceId: string): Promise<boolean>;
  ask(deviceId: string, request: Ask): Promise<Reply>;
  diagnose(deviceId: string): Promise<Step[]>;
  upload(deviceId: string, folder: string): Promise<number>;
  download(deviceId: string, path: string, size: number, modified: number): Promise<boolean>;
  stopTransfer(id: number): Promise<void>;
  repeatTransfer(id: number, replace: boolean): Promise<void>;
  clearTransfers(): Promise<void>;
  openTerminal(deviceId: string, size: TerminalSize, listener: (news: TerminalNews) => void): Promise<number>;
  writeTerminal(id: number, text: string): Promise<void>;
  resizeTerminal(id: number, size: TerminalSize): Promise<void>;
  closeTerminal(id: number): Promise<void>;
}
