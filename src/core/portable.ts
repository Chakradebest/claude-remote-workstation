import type { Device, Project, Workstation } from "./model";
import { checkDevice, checkProject, isRecord } from "./validate";

/** Profile files: devices and projects, without shortcuts, settings or activity. */
const FORMAT = "claude-remote-workstation-profiles";
const FORMAT_VERSION = 1;

export interface ExportChoices {
  /** Network addresses and folder locations. */
  locations: boolean;
  /** Notes and tasks. */
  notes: boolean;
}

export function exportProfiles(data: Workstation, include: ExportChoices): string {
  const devices = data.devices.map(({ address, port, hardware, ...rest }) => {
    const { notes, ...parts } = hardware;
    return { ...rest, ...(include.locations && { address, port }), hardware: { ...parts, ...(include.notes && { notes }) } };
  });
  const projects = data.projects.map(({ folder, notes, tasks, ...rest }) => ({
    ...rest, ...(include.locations && { folder }), ...(include.notes && { notes, tasks }),
  }));
  return `${JSON.stringify({ format: FORMAT, version: FORMAT_VERSION, exportedAt: new Date().toISOString(), devices, projects }, null, 2)}\n`;
}

export interface ImportPlan {
  devices: Device[];
  projects: Project[];
  /** How many of them are already here. */
  existing: number;
  /** What each item in the file contained, so left-out details aren't erased. */
  raw: Map<string, Record<string, unknown>>;
}
export type ImportResult = { ok: true; plan: ImportPlan } | { ok: false; message: string; details: string[] };

/** Checks a whole file before anything changes. One bad entry refuses the file. */
export function readProfiles(text: string, data: Workstation): ImportResult {
  const fail = (message: string, details: string[] = []): ImportResult => ({ ok: false, message, details });
  let file: unknown;
  try {
    file = JSON.parse(text.replace(/^\uFEFF/, ""));
  } catch {
    return fail("This file isn't valid JSON, so it may be damaged or a different kind of file.");
  }
  if (!isRecord(file) || file.format !== FORMAT) return fail("This isn't a profile file from Claude Remote Workstation.");
  if (typeof file.version !== "number" || file.version > FORMAT_VERSION) return fail("This file was made by a newer version. Update the app, then import it again.");
  const lists = [file.devices ?? [], file.projects ?? []];
  if (!lists.every(Array.isArray)) return fail("The file's device or project list is damaged.");

  const plan: ImportPlan = { devices: [], projects: [], existing: 0, raw: new Map() };
  const details: string[] = [];
  const read = <T extends { id: string }>(items: unknown[], label: string, check: typeof checkDevice | typeof checkProject, into: T[]) =>
    items.forEach((item, index) => {
      const result = check(item);
      const name = isRecord(item) && typeof item.name === "string" && item.name ? `“${item.name.slice(0, 60)}”` : `number ${index + 1}`;
      if (!result.ok) return void details.push(`${label} ${name}: ${Object.values(result.errors)[0]}`);
      if (!isRecord(item) || typeof item.id !== "string") return void details.push(`${label} ${name}: The ID is missing.`);
      if (into.some((other) => other.id === item.id)) return void details.push(`${label} ${name}: It appears twice.`);
      into.push(result.value as unknown as T);
      plan.raw.set(`${label}:${item.id}`, item);
    });
  read(lists[0] as unknown[], "Device", checkDevice, plan.devices);
  read(lists[1] as unknown[], "Project", checkProject, plan.projects);
  if (details.length) return fail("Some entries in this file aren't valid. Nothing was imported.", details);
  if (!plan.devices.length && !plan.projects.length) return fail("This file has no devices or projects.");
  const here = new Set([...data.devices, ...data.projects].map((item) => item.id));
  plan.existing = [...plan.devices, ...plan.projects].filter((item) => here.has(item.id)).length;
  return { ok: true, plan };
}

/** Adds what is new. Items that are already here change only if `replace` is on. */
export function applyImport(data: Workstation, plan: ImportPlan, replace: boolean): Workstation {
  const merge = <T extends { id: string }>(label: string, current: T[], incoming: T[], combine: (old: T, next: T, raw: Record<string, unknown>) => T): T[] => {
    const next = new Map(incoming.map((item) => [item.id, item]));
    const kept = current.map((item) => {
      const other = next.get(item.id);
      next.delete(item.id);
      return other && replace ? combine(item, other, plan.raw.get(`${label}:${item.id}`) ?? {}) : item;
    });
    return [...kept, ...next.values()];
  };
  const devices = merge("Device", data.devices, plan.devices, (old, next, raw) => ({
    ...next,
    ...(!("address" in raw) && { address: old.address, port: old.port }),
    hardware: isRecord(raw.hardware) && "notes" in raw.hardware ? next.hardware : { ...next.hardware, notes: old.hardware.notes },
  }));
  const known = new Set(devices.map((device) => device.id));
  const projects = merge("Project", data.projects, plan.projects, (old, next, raw) => ({
    ...next,
    ...(!("folder" in raw) && { folder: old.folder }),
    ...(!("notes" in raw) && { notes: old.notes, tasks: old.tasks }),
  })).map((project) => (project.deviceId && !known.has(project.deviceId) ? { ...project, deviceId: null } : project));
  return { ...data, devices, projects };
}
