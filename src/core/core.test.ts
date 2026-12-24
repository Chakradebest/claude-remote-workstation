import { describe, expect, it } from "vitest";
import { SCHEMA_VERSION, starterData, type Workstation } from "./model";
import { applyImport, exportProfiles, readProfiles } from "./portable";
import { PRESETS } from "./presets";
import { readStored } from "./stored";
import { checkDevice, checkProject, checkShortcut, isAddress, looksSecret } from "./validate";

const errorsOf = (result: { ok: true } | { ok: false; errors: Record<string, string> }) => (result.ok ? {} : result.errors);

function filled(): Workstation {
  const data = starterData("windows");
  Object.assign(data.devices[1]!, { address: "chromebook.local", port: 2222 });
  data.devices[1]!.hardware.notes = "private note";
  Object.assign(data.projects[0]!, { folder: "C:\\secret place", notes: "private note", tasks: [{ id: "t", text: "private task", done: false }] });
  data.shortcuts.push({ id: "s", name: "SSH", program: "wt", args: ["ssh", "{host}"], deviceId: "lubuntu-chromebook" });
  return data;
}

describe("validation", () => {
  it("accepts all starter data", () => {
    for (const os of ["windows", "linux"]) {
      const data = starterData(os);
      expect(data.devices.map(checkDevice).every((r) => r.ok)).toBe(true);
      expect(data.projects.map(checkProject).every((r) => r.ok)).toBe(true);
    }
  });
  it("explains what is wrong with a device", () => {
    const errors = errorsOf(checkDevice({ name: "  ", address: "not a host", port: 70000, kind: "toString" }));
    expect(Object.keys(errors).sort()).toEqual(["address", "kind", "name", "port"]);
    expect(errors.name).toBe("Enter a name.");
    expect(errorsOf(checkDevice({ name: "x".repeat(81) })).name).toContain("80");
    expect(errorsOf(checkDevice({ name: "a", hardware: { accessories: "mouse" } })).accessories).toBeTruthy();
    expect(checkDevice(null).ok || checkDevice([]).ok).toBe(false);
  });
  it("checks addresses", () => {
    for (const good of ["pc", "pc.local", "192.168.1.20", "fe80::1", "::1"]) expect(isAddress(good), good).toBe(true);
    for (const bad of ["-oProxyCommand=x", "a b", "a..b", "http://a", "user@a", "a;b", ""]) expect(isAddress(bad), bad).toBe(false);
  });
  it("keeps passwords out of shortcuts", () => {
    for (const bad of ["/p:hunter2", "--password=x", "-pw", "--token", "rdp://me:pass@host", "password=abc"]) expect(looksSecret(bad), bad).toBe(true);
    for (const good of ["/v:{host}", "ssh", "-p", "name@{host}", "rdp://{host}", "--profile", "C:\\passwords\\tool"]) expect(looksSecret(good), good).toBe(false);
    expect(errorsOf(checkShortcut({ name: "a", program: "b", args: ["/p:x1"] })).args).toContain("password");
  });
  it("needs a device when an option uses its address", () => {
    expect(errorsOf(checkShortcut({ name: "a", program: "b", args: ["{host}"] })).deviceId).toBeTruthy();
    for (const preset of [...PRESETS.windows, ...PRESETS.linux]) expect(checkShortcut({ ...preset, deviceId: "d" }).ok, preset.name).toBe(true);
  });
});

describe("saved data", () => {
  it("comes back the same", () => {
    const data = filled();
    expect(readStored(JSON.stringify(data))).toEqual({ ok: true, dropped: 0, data });
  });
  it("tells damaged and newer files apart", () => {
    for (const text of ["", "{", "[]", "null", "{}"]) expect(readStored(text)).toEqual({ ok: false, reason: "damaged" });
    expect(readStored(JSON.stringify({ schemaVersion: SCHEMA_VERSION + 1 }))).toEqual({ ok: false, reason: "newer" });
  });
  it("adds missing settings and keeps the existing ones", () => {
    const loaded = readStored(JSON.stringify({ schemaVersion: 1, settings: { mode: "dark", surface: "wrong" } }));
    expect(loaded.ok && loaded.data.settings).toMatchObject({ mode: "dark", surface: "auto", editor: "code" });
  });
  it("drops only unreadable items, counts them and repairs links", () => {
    const data = filled() as unknown as { devices: unknown[] };
    data.devices[1] = { name: 5 };
    const loaded = readStored(JSON.stringify(data));
    if (!loaded.ok) throw new Error();
    expect([loaded.dropped, loaded.data.devices.length, loaded.data.projects[0]!.deviceId]).toEqual([1, 2, null]);
  });
});

describe("profile files", () => {
  const read = (text: string, data = starterData("windows")) => {
    const result = readProfiles(text, data);
    if (!result.ok) throw new Error(result.message);
    return result.plan;
  };
  it("leaves out private details unless asked, and shortcuts always", () => {
    const text = exportProfiles(filled(), { locations: false, notes: false });
    for (const word of ["private", "secret", "chromebook.local", "2222", "shortcuts", "{host}"]) expect(text).not.toContain(word);
    const all = exportProfiles(filled(), { locations: true, notes: true });
    for (const word of ["private note", "private task", "secret place", "chromebook.local"]) expect(all).toContain(word);
  });
  it("restores everything on an empty installation", () => {
    const source = filled();
    const empty = { ...source, devices: [], projects: [] };
    const result = applyImport(empty, read(exportProfiles(source, { locations: true, notes: true }), empty), false);
    expect([result.devices, result.projects]).toEqual([source.devices, source.projects]);
  });
  it("keeps what is here, or replaces it without erasing left-out details", () => {
    const here = filled();
    const other = structuredClone(here);
    other.devices[1]!.name = "Renamed";
    other.projects[0]!.name = "Renamed too";
    const plan = read(exportProfiles(other, { locations: false, notes: false }), here);
    expect(plan.existing).toBe(8);
    expect(applyImport(here, plan, false)).toEqual(here);
    const replaced = applyImport(here, plan, true);
    expect(replaced.devices[1]).toMatchObject({ name: "Renamed", address: "chromebook.local", port: 2222, hardware: { notes: "private note" } });
    expect(replaced.projects[0]).toMatchObject({ name: "Renamed too", folder: "C:\\secret place", notes: "private note" });
    expect(replaced.projects[0]!.tasks).toHaveLength(1);
  });
  it("refuses invalid files with a reason", () => {
    const wrap = (rest: object) => JSON.stringify({ format: "claude-remote-workstation-profiles", version: 1, ...rest });
    const message = (text: string) => {
      const result = readProfiles(text, starterData("windows"));
      return result.ok ? "accepted" : [result.message, ...result.details].join(" ");
    };
    expect(message("not json")).toContain("valid JSON");
    expect(message('{"devices":[]}')).toContain("isn't a profile file");
    expect(message(wrap({ version: 9 }))).toContain("newer version");
    expect(message(wrap({ devices: {} }))).toContain("damaged");
    expect(message(wrap({}))).toContain("no devices");
    expect(message(wrap({ devices: [{ id: "a", name: "ok" }, { id: "b", name: "Bad", port: -1 }] }))).toContain("“Bad”");
    expect(message(wrap({ devices: [{ id: "a", name: "x" }, { id: "a", name: "y" }] }))).toContain("twice");
    expect(message(wrap({ devices: [{ name: "x" }] }))).toContain("ID is missing");
  });
});
