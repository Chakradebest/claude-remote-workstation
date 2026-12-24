import {
  DEVICE_KINDS, emptyHardware, newId,
  type Device, type DeviceKind, type Project, type Shortcut, type Task,
} from "./model";

/** Checks for forms and for imported files, so both follow the same rules. */
export type Errors = Record<string, string>;
export type Checked<T> = { ok: true; value: T } | { ok: false; errors: Errors };

type Raw = Record<string, unknown>;
export const isRecord = (value: unknown): value is Raw =>
  typeof value === "object" && value !== null && !Array.isArray(value);

export const LIMITS = { name: 80, short: 120, description: 300, path: 1000, notes: 20000, list: 50, tasks: 500, args: 30 };

const HOST = /^(?=.{1,253}$)[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)*\.?$/i;
const IPV6 = /^[0-9a-f]*:[0-9a-f:.]+(%[a-z0-9]+)?$/i;
/** A leading dash is refused: programs would read the address as an option. */
export const isAddress = (text: string) => HOST.test(text) || IPV6.test(text);

const SECRETS = [
  /(^|\s)[-/]{1,2}(p|pw|pass|passwd|password|token|secret|api-?key)[:=]\S/i,
  /^-{1,2}(pw|pass|passwd|password|token|secret|api-?key)$/i,
  /\b(password|passwd|token|secret|api[-_]?key)\s*=\s*\S/i,
  /:\/\/[^/\s:@]+:[^/\s@]+@/,
];
/** Whether an argument seems to hold a password or token. */
export const looksSecret = (argument: string) => SECRETS.some((pattern) => pattern.test(argument));

/** Reads fields one by one and collects what is wrong with them. */
class Reader {
  errors: Errors = {};
  constructor(private raw: Raw) {}

  text(field: string, label: string, max: number, required = false, multiline = false): string {
    const value = this.raw[field] ?? "";
    if (typeof value !== "string") return this.fail(field, `${label} must be text.`);
    // Control characters could hide part of a name or path.
    const pattern = multiline ? /[\u0000-\u0008\u000b\u000c\u000e-\u001f]/ : /[\u0000-\u001f]/;
    if (pattern.test(value)) return this.fail(field, `${label} contains characters that can't be shown.`);
    const text = multiline ? value : value.trim();
    if (required && !text.trim()) return this.fail(field, `Enter ${/^[aeiou]/i.test(label) ? "an" : "a"} ${label.toLowerCase()}.`);
    if (text.length > max) return this.fail(field, `${label} can have up to ${max} characters.`);
    return text;
  }
  list(field: string, label: string, maxItems: number): string[] {
    const value = this.raw[field] ?? [];
    if (!Array.isArray(value) || value.some((item) => typeof item !== "string")) {
      this.fail(field, `${label} must be a list of text.`);
      return [];
    }
    const items = value.map((item: string) => item.trim()).filter(Boolean);
    if (items.length > maxItems) this.fail(field, `${label} can have up to ${maxItems} lines.`);
    if (items.some((item) => item.length > LIMITS.path)) this.fail(field, `A line in ${label.toLowerCase()} is too long.`);
    return items;
  }
  id(field = "id"): string {
    const value = this.raw[field];
    if (value === undefined) return newId();
    return typeof value === "string" && /^[\w-]{1,64}$/.test(value) ? value : this.fail(field, "The ID isn't valid.");
  }
  link(field: string): string | null {
    const value = this.raw[field];
    return typeof value === "string" && value !== "" ? value : null;
  }
  date(field: string): string {
    const value = this.raw[field];
    return typeof value === "string" && !Number.isNaN(Date.parse(value)) ? value : new Date().toISOString();
  }
  fail(field: string, message: string): "" {
    this.errors[field] ??= message;
    return "";
  }
  done<T>(value: T): Checked<T> {
    return Object.keys(this.errors).length ? { ok: false, errors: this.errors } : { ok: true, value };
  }
}

export function checkDevice(raw: unknown): Checked<Device> {
  if (!isRecord(raw)) return { ok: false, errors: { name: "This isn't a device profile." } };
  const read = new Reader(raw);
  const kind = raw.kind ?? "other";
  if (typeof kind !== "string" || !Object.hasOwn(DEVICE_KINDS, kind)) read.fail("kind", "Choose a type from the list.");
  const address = read.text("address", "Address", 253);
  if (address && !isAddress(address)) read.fail("address", "Use a host name or IP address, such as chromebook.local or 192.168.1.20.");
  const port = raw.port ?? 22;
  if (typeof port !== "number" || !Number.isInteger(port) || port < 1 || port > 65535) read.fail("port", "Use a number from 1 to 65535.");
  const value: Device = {
    id: read.id(),
    name: read.text("name", "Name", LIMITS.name, true),
    kind: kind as DeviceKind,
    os: read.text("os", "Operating system", LIMITS.short),
    description: read.text("description", "Description", LIMITS.description),
    address,
    port: port as number,
    favorite: raw.favorite === true,
    hardware: emptyHardware(),
    updatedAt: read.date("updatedAt"),
  };
  if (raw.hardware !== undefined && !isRecord(raw.hardware)) read.fail("hardware", "The hardware details aren't valid.");
  const part = new Reader(isRecord(raw.hardware) ? raw.hardware : {});
  value.hardware = {
    model: part.text("model", "Model", LIMITS.short),
    architecture: part.text("architecture", "Architecture", LIMITS.short),
    ram: part.text("ram", "RAM", LIMITS.short),
    storage: part.text("storage", "Storage", LIMITS.short),
    accessories: part.list("accessories", "Accessories", LIMITS.list),
    notes: part.text("notes", "Notes", LIMITS.notes, false, true),
  };
  Object.assign(read.errors, part.errors);
  return read.done(value);
}

export function checkProject(raw: unknown): Checked<Project> {
  if (!isRecord(raw)) return { ok: false, errors: { name: "This isn't a project." } };
  const read = new Reader(raw);
  const tasks: Task[] = [];
  if (raw.tasks !== undefined && !Array.isArray(raw.tasks)) read.fail("tasks", "Tasks must be a list.");
  for (const item of Array.isArray(raw.tasks) ? raw.tasks : []) {
    const task = new Reader(isRecord(item) ? item : {});
    tasks.push({ id: task.id(), text: task.text("text", "Task", LIMITS.description, true), done: isRecord(item) && item.done === true });
    if (Object.keys(task.errors).length) read.fail("tasks", "One of the tasks isn't valid.");
  }
  if (tasks.length > LIMITS.tasks) read.fail("tasks", `A project can have up to ${LIMITS.tasks} tasks.`);
  return read.done<Project>({
    id: read.id(),
    name: read.text("name", "Name", LIMITS.name, true),
    description: read.text("description", "Description", LIMITS.description),
    deviceId: read.link("deviceId"),
    folder: read.text("folder", "Folder", LIMITS.path),
    stage: raw.stage === "planned" ? "planned" : "active",
    notes: read.text("notes", "Notes", LIMITS.notes, false, true),
    tasks,
    updatedAt: read.date("updatedAt"),
  });
}

export function checkShortcut(raw: unknown): Checked<Shortcut> {
  if (!isRecord(raw)) return { ok: false, errors: { name: "This isn't a shortcut." } };
  const read = new Reader(raw);
  const args = read.list("args", "Options", LIMITS.args);
  if (args.some(looksSecret)) read.fail("args", "This looks like a password or token. Leave it out and let the application ask for it.");
  const deviceId = read.link("deviceId");
  if (!deviceId && args.some((item) => item.includes("{host}"))) read.fail("deviceId", "Choose a device: {host} is replaced with its address.");
  return read.done<Shortcut>({
    id: read.id(),
    name: read.text("name", "Name", LIMITS.name, true),
    program: read.text("program", "Program", LIMITS.path, true),
    args,
    deviceId,
  });
}
