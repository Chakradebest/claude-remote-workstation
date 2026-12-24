import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Backend } from "../backend";
import { browserBackend } from "../backend/browser";
import { exportProfiles } from "../core/portable";
import { starterData } from "../core/model";
import { when } from "../ui/time";
import { App } from "./app";
import { Store, StoreContext } from "./store";
import { THEMES, colorsOf, contrast, mix } from "./themes";

beforeEach(() => {
  localStorage.clear();
  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  Element.prototype.scrollTo = () => {};
  Element.prototype.scrollIntoView = () => {};
  // jsdom has no modal dialogs.
  HTMLDialogElement.prototype.showModal = function () { this.setAttribute("open", ""); };
  HTMLDialogElement.prototype.close = function () { this.removeAttribute("open"); };
});
afterEach(cleanup);

async function start(change: Partial<Backend> = {}) {
  const store = new Store({ ...browserBackend(), platform: async () => ({ os: "windows", dataDir: "here", version: "1" }), ...change });
  await store.load();
  const view = render(<StoreContext value={store}><App /></StoreContext>);
  return { store, user: userEvent.setup(), restart: async () => { await store.flush(); view.unmount(); return start(change); } };
}
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const field = (name: string | RegExp) => within(screen.getByRole("dialog")).getByLabelText(name);

describe("devices", () => {
  it("adds, edits and removes a device, and remembers it after a restart", async () => {
    let app = await start();
    await app.user.click(button("Add device"));
    await app.user.type(field("Name"), "Router box");
    await app.user.type(field(/Address/), "bad address");
    await app.user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Add device" }));
    expect(field(/Address/).getAttribute("aria-invalid")).toBe("true");
    expect(document.activeElement).toBe(field(/Address/));
    await app.user.clear(field(/Address/));
    await app.user.type(field(/Address/), "192.168.1.1");
    await app.user.keyboard("{Enter}");
    expect(screen.queryByRole("dialog")).toBeNull();

    app = await app.restart();
    expect(screen.getByRole("heading", { name: "Router box" })).toBeTruthy();
    await app.user.click(button("More for Router box"));
    await app.user.click(screen.getByRole("menuitem", { name: "Edit" }));
    await app.user.clear(field("Name"));
    await app.user.type(field("Name"), "Attic router{Enter}");

    app = await app.restart();
    await app.user.click(button("More for Attic router"));
    await app.user.click(screen.getByRole("menuitem", { name: "Remove" }));
    expect(document.activeElement?.textContent).toBe("Cancel");
    await app.user.click(button("Remove device"));

    app = await app.restart();
    expect(screen.queryByRole("heading", { name: "Attic router" })).toBeNull();
    expect(screen.getByText("Removed Attic router")).toBeTruthy();
  });
  it("searches, clears and puts favorites first", async () => {
    const { user } = await start();
    await user.click(button("Favorite Fire TV Stick"));
    expect(screen.getAllByRole("heading", { level: 2 })[0]!.textContent).toBe("Fire TV Stick");
    await user.keyboard("/");
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole("searchbox")));
    await user.keyboard("lubuntu");
    expect(screen.queryByRole("heading", { name: "Main PC" })).toBeNull();
    await user.keyboard(" nothing");
    await user.click(button("Clear search"));
    expect(screen.getByRole("heading", { name: "Main PC" })).toBeTruthy();
  });
  it("shows a connection only after a check", async () => {
    const { user } = await start({ checkDevice: async () => "no-answer" });
    await user.click(button("Add an address for Lubuntu Chromebook"));
    await user.type(field(/Address/), "chromebook.local{Enter}");
    expect(screen.getByText("Not checked")).toBeTruthy();
    await user.click(button("Check Lubuntu Chromebook"));
    expect(await screen.findByText(/No answer at/)).toBeTruthy();
  });
});

describe("projects", () => {
  it("keeps tasks and notes", async () => {
    let app = await start();
    await app.user.keyboard("{Control>}2{/Control}");
    await app.user.click(button(/Blender VFX Studio/));
    await app.user.type(screen.getByLabelText("New task"), "Try geometry nodes{Enter}");
    await app.user.click(screen.getByRole("checkbox", { name: "Try geometry nodes" }));
    await app.user.type(screen.getByLabelText("Notes"), "Line one{Enter}Line two");
    app = await app.restart();
    await app.user.click(button("Projects"));
    await app.user.click(button(/Blender VFX Studio/));
    expect((screen.getByLabelText("Notes") as HTMLTextAreaElement).value).toBe("Line one\nLine two");
    expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(true);
    expect(screen.getByText("Finished “Try geometry nodes”")).toBeTruthy();
  });
});

describe("shortcuts", () => {
  it("refuses passwords, and explains a missing application", async () => {
    const launchShortcut = vi.fn(() => Promise.reject({ code: "program-missing", detail: "nothere" }));
    const { user } = await start({ launchShortcut });
    await user.click(button("Apps"));
    await user.click(button("Add shortcut"));
    await user.type(field("Name"), "Desk");
    await user.type(field("Program"), "nothere");
    await user.type(field("Options"), "/p:secret1");
    const save = () => user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Add shortcut" }));
    await save();
    expect(screen.getByText(/looks like a password/)).toBeTruthy();
    expect(localStorage.getItem("workstation")).not.toContain("secret1");
    await user.clear(field("Options"));
    await save();
    expect(await screen.findByText(/Not found on this computer/)).toBeTruthy();
    expect(launchShortcut).not.toHaveBeenCalled();
    await user.click(button("Open Desk"));
    expect(await screen.findByText(/Couldn't find nothere/)).toBeTruthy();
    expect(launchShortcut).toHaveBeenCalledTimes(1);
  });
});

describe("profile files", () => {
  it("previews an import, and explains a refused one", async () => {
    let file = "nonsense";
    const { user, store } = await start({ importProfiles: async () => file });
    await user.click(button("Settings"));
    await user.click(button("Import"));
    expect(await screen.findByText(/isn't valid JSON/)).toBeTruthy();
    await user.click(within(screen.getByRole("dialog")).getAllByRole("button", { name: "Close" })[1]!);
    const other = starterData("windows");
    other.devices.push({ ...other.devices[0]!, id: "new-one", name: "New one" });
    file = exportProfiles(other, { locations: true, notes: true });
    await user.click(button("Import"));
    expect(await screen.findByText(/8 of them are already here/)).toBeTruthy();
    expect(store.state.data.devices).toHaveLength(3);
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Import" }));
    expect(store.state.data.devices).toHaveLength(4);
  });
});

describe("saved data problems", () => {
  it("restores the backup of a damaged file, and keeps the damaged one", async () => {
    const backup = starterData("windows");
    backup.devices[0]!.name = "From backup";
    localStorage.setItem("workstation", "{ half");
    localStorage.setItem("backup", JSON.stringify(backup));
    await start();
    expect(screen.getByRole("heading", { name: "From backup" })).toBeTruthy();
    expect(screen.getByRole("alert").textContent).toContain("previous save was restored");
    expect(localStorage.getItem("kept")).toBe("{ half");
  });
  it("never overwrites data it can't read", async () => {
    const saveState = vi.fn(async () => {});
    let broken = true;
    const { user } = await start({ saveState, loadState: async () => { if (broken) throw { code: "load-failed", detail: "Access denied" }; return null; } });
    expect(screen.getByRole("alert").textContent).toContain("Access denied");
    expect(saveState).not.toHaveBeenCalled();
    broken = false;
    await user.click(button("Try again"));
    expect(await screen.findByRole("heading", { name: "Main PC" })).toBeTruthy();
  });
  it("says so when saving fails, and tries again with the next change", async () => {
    let full = false;
    const saved: string[] = [];
    const { user, store } = await start({ saveState: async (text) => { if (full) throw { code: "save-failed", detail: "The disk is full." }; saved.push(text); } });
    full = true;
    await user.click(button("Favorite Main PC"));
    expect(await screen.findByText(/disk is full/)).toBeTruthy();
    expect(store.state.unsaved).toBe(true);
    full = false;
    await store.flush();
    expect(saved.at(-1)).toContain('"favorite": true');
  });
});

describe("keyboard", () => {
  it("opens, moves through and closes a menu", async () => {
    const { user } = await start();
    button("More for Main PC").focus();
    await user.keyboard("{Enter}");
    expect(document.activeElement?.textContent).toBe("Edit");
    await user.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}{ArrowUp}");
    expect(document.activeElement?.textContent).toBe("Remove");
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).toBeNull();
    expect(document.activeElement).toBe(button("More for Main PC"));
  });
});

describe("themes", () => {
  it.each(Object.keys(THEMES).flatMap((id) => [[id, "dark"], [id, "light"]]))("%s %s is readable", (id, mode) => {
    const dark = mode === "dark";
    const c = colorsOf(id!, dark) as Record<string, string>;
    const meanings = dark ? ["#5ccb8b", "#e2b04a", "#ff8a80"] : ["#0f5229", "#6e4600", "#a3201b"];
    // Glass at its thinnest over the strongest colour that can lie behind it.
    const sidebar = mix(c.raised!, c.glow!, 0.62);
    const selected = (ground: string) => mix(c.accent!, ground, 0.13);
    for (const ground of [c.canvas!, c.surface!, c.raised!, c.glow!, sidebar]) {
      expect(contrast(c.text!, ground)).toBeGreaterThanOrEqual(7);
      expect(contrast(c["text-2"]!, ground)).toBeGreaterThanOrEqual(4.5);
      expect(contrast(c.text!, selected(ground))).toBeGreaterThanOrEqual(4.5);
      expect(contrast(c["text-2"]!, selected(ground))).toBeGreaterThanOrEqual(4.5);
      expect(contrast(c["control-line"]!, ground)).toBeGreaterThanOrEqual(3);
      expect(contrast(c.accent!, ground)).toBeGreaterThanOrEqual(3);
      for (const color of meanings) expect(contrast(color, ground)).toBeGreaterThanOrEqual(4.5);
    }
    expect(contrast(c["on-primary"]!, c.primary!)).toBeGreaterThanOrEqual(4.5);
  });
});

it("writes times people can read", () => {
  const now = new Date(2026, 11, 23, 14, 0);
  const at = (...parts: [number, number, number, number]) => when(new Date(2026, ...parts).toISOString(), now);
  expect(at(11, 23, 13, 59)).toBe("1 min ago");
  expect(at(11, 23, 9, 5)).toMatch(/^Today, /);
  expect(at(11, 22, 23, 0)).toMatch(/^Yesterday, /);
  expect(at(10, 2, 9, 0)).toMatch(/2026/);
});
