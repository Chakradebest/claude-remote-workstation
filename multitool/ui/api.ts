export type Kind = "wifi" | "bluetooth" | "network" | "inventory" | "website";
export interface Job { id: string; kind: Kind; target: string; state: "running" | "done" | "stopped" | "failed"; percent: number; text: string; record: string | null }
export interface Overview {
  version: string; now: number; desktop: boolean;
  system: { model: string; host: string; os: string; kernel: string; architecture: string; cpu: string; cores: number; memory: number; disk: string; firmware: string };
  tools: Record<"wifi" | "bluetooth" | "network" | "website", boolean>;
}
export interface Health {
  cpu: [number, number]; load: string; memory: [number, number]; swap: [number, number]; disk: [number, number]; uptime: number;
  temperatures: [string, number][]; battery: { percent: number; status: string; wear: number | null } | null; failed: string[];
}
export interface Device { bus: string; kind: string; name: string; id: string; driver: string; state: "working" | "driver-idle" | "no-driver" | "passive"; detail: string }
export interface Hardware { devices: Device[]; abilities: { name: string; state: "yes" | "no" | "unknown"; detail: string }[] }
export interface Interface { name: string; kind: string; driver: string; up: boolean; speed: number | null; duplex: string; mac: string; addresses: string[]; received: number; sent: number; errors: number }
export interface Network { interfaces: Interface[]; gateways: [string, string][]; nameServers: string[]; repair: { state: "good" | "none" | "portal" | "names" | "internet"; did: string[]; at: number } | null }
export interface Assessment { id: string; name: string; owner: string; authorization: string; targets: string[]; methods: string[]; starts: number; ends: number; rate: number; contact: string; stopConditions: string; confirmed: boolean; closed: boolean; created: number }
export interface RecordInfo { id: string; kind: Kind; target: string; assessment: string | null; at: number; intact: boolean; findings: number | null }
export interface Finding { risk: "high" | "medium" | "low" | "info"; title: string; why: string; fix: string; evidence: string }
export interface Notice { state: "good" | "warn" | "bad" | "none"; title: string; text: string }
export interface WifiNetwork { name: string; address: string; channel: number; frequency: number; signal: number; rate: string; security: string; rating: "open" | "broken" | "weak" | "good" | "strong"; connected: boolean }

export class Problem extends Error {
  constructor(message: string, readonly fields: Record<string, string> = {}) { super(message); }
}

async function ask<T>(path: string, options?: RequestInit): Promise<T> {
  let answer: Response | undefined;
  // The browser drops requests while the network changes. Reading again is harmless, so only
  // several failures in a row mean that nothing is there.
  for (let tries = options ? 1 : 8; !answer; tries--) {
    try {
      answer = await fetch(`/api/${path}`, options);
    } catch {
      if (tries <= 1) throw new Problem("HackOS doesn't answer. Wait a few seconds and try again.");
      await new Promise((done) => setTimeout(done, 500));
    }
  }
  if (answer.status === 403) throw new Problem("This window is out of date. Open HackOS again from the menu.");
  const data = await answer.json();
  if (!answer.ok) throw new Problem(data.error ?? "That didn't work.", data.fields);
  return data as T;
}
export const get = <T,>(path: string) => ask<T>(path);
/** Joins a network, and waits for how it went. */
export async function join(network: { name: string; security: string; password: string; band: string }) {
  await post("wifi/join", network);
  for (;;) {
    await new Promise((done) => setTimeout(done, 700));
    const now = await get<{ state: "idle" | "busy" | "good" | "bad"; text?: string }>("wifi/join");
    if (now.state === "bad") throw new Problem(now.text ?? "It didn't connect.");
    if (now.state !== "busy") return;
  }
}
export const post = <T,>(path: string, body: unknown = {}) => ask<T>(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
