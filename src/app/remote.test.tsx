import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { browserBackend } from "../backend/browser";
import { noRemote, type Info, type Link, type RemoteBackend, type RemoteState, type Reply } from "../backend/remote";
import { bytes, duration } from "../ui/format";
import { App } from "./app";
import { Store, StoreContext } from "./store";

const info: Info = { model: "Parrot", os: "Lubuntu 26.04 LTS", kernel: "7", architecture: "x86_64", cpu: "Celeron 1007U", memory: "3.8 GB", storage: "14.6 GB", home: "/home/me", clock: Date.now() / 1000, services: [], ports: [] };
const cable = { index: 3, kind: "ethernet" as const, name: "Ethernet", hardware: "Realtek 2.5GbE", up: true };
const connected: Link = { phase: "connected", name: "parrot", key: "ab".repeat(32), version: "0.2.0", via: cable, address: "[fe80::1]:47800",
  stats: { cpu: 12, memoryUsed: 1e9, memoryTotal: 4e9, diskUsed: 9e9, diskTotal: 15e9, uptime: 90000, temperature: 51, battery: 80, charging: false, agentMemory: 8e5 } };

beforeEach(() => {
  localStorage.clear();
  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  Element.prototype.scrollTo = () => {};
  HTMLDialogElement.prototype.showModal = function () { this.setAttribute("open", ""); };
  HTMLDialogElement.prototype.close = function () { this.removeAttribute("open"); };
});
afterEach(cleanup);

async function start(change: Partial<RemoteBackend>, first: Partial<RemoteState> = {}) {
  let listener: (state: RemoteState) => void = () => {};
  const base = browserBackend();
  const search = vi.fn(async () => {});
  const remote: RemoteBackend = { ...base.remote, search, onChange: (l) => { listener = l; }, state: async () => ({ ...noRemote(), ports: [cable], ...first }), ...change };
  const store = new Store({ ...base, remote, platform: async () => ({ os: "windows", dataDir: "", version: "1" }) });
  await store.load();
  render(<StoreContext value={store}><App /></StoreContext>);
  return { store, search, user: userEvent.setup(), now: (state: Partial<RemoteState>) => act(() => listener({ ...noRemote(), ports: [cable], ...state })) };
}
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const dialog = () => within(screen.getByRole("dialog"));

it("pairs with a found device, makes a profile and fills in its hardware", async () => {
  const pair = vi.fn(async (_key: string, code: string): Promise<Reply> => (code === "123456" ? { reply: "done" } : { reply: "problem", code: "wrong-code", detail: "" }));
  const { user, store, search, now } = await start({ pair, ask: async () => ({ reply: "info", ...info }) });
  expect(search).toHaveBeenCalledWith(true, true);
  await user.click(button("Connect device"));
  expect(dialog().getByText("Looking for devices")).toBeTruthy();
  now({ found: [{ key: connected.key, name: "parrot", version: "0.2.0", kinds: ["ethernet"], pairedTo: null }] });
  await user.type(dialog().getByLabelText("Pairing code"), "12{Enter}");
  expect(dialog().getByText("The code has six digits.")).toBeTruthy();
  expect(pair).not.toHaveBeenCalled();
  await user.clear(dialog().getByLabelText("Pairing code"));
  await user.type(dialog().getByLabelText("Pairing code"), "999999{Enter}");
  expect(await dialog().findByText(/code isn't right/)).toBeTruthy();
  await user.type(dialog().getByLabelText("Pairing code"), "123 456{Enter}");
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  const device = store.state.data.devices.at(-1)!;
  expect(device.name).toBe("parrot");
  now({ links: { [device.id]: connected } });
  expect(await screen.findByText("Connected, Ethernet")).toBeTruthy();
  expect(screen.getByText("Through Realtek 2.5GbE")).toBeTruthy();
  await waitFor(() => expect(store.state.data.devices.at(-1)!.hardware.model).toBe("Parrot"), { timeout: 2000 });
  // Keys are never part of the data that is saved with the profiles.
  expect(JSON.stringify(store.state.data)).not.toContain(connected.key);
});

it("keeps what the user wrote on the hardware page", async () => {
  const { user, store } = await start({ ask: async () => ({ reply: "info", ...info }) }, { links: { "lubuntu-chromebook": connected } });
  store.update((data) => ({ ...data, devices: data.devices.map((d) => ({ ...d, hardware: { ...d.hardware, model: "My own words" } })) }));
  await user.click(button("Open Lubuntu Chromebook"));
  await user.click(button("Fill in Hardware page"));
  await waitFor(() => expect(store.state.data.devices[1]!.hardware.ram).toBe("3.8 GB"));
  expect(store.state.data.devices[1]!.hardware.model).toBe("My own words");
});

it("asks before restarting the device", async () => {
  const ask = vi.fn(async (_id: string, request: { ask: string }): Promise<Reply> => (request.ask === "info" ? { reply: "info", ...info, clock: 1e9 } : { reply: "done" }));
  const { user } = await start({ ask }, { links: { "lubuntu-chromebook": connected } });
  await user.click(button("Open Lubuntu Chromebook"));
  expect(await screen.findByText(/Its clock is wrong/)).toBeTruthy();
  await user.click(button("Restart device"));
  expect(document.activeElement?.textContent).toBe("Cancel");
  expect(ask.mock.calls.some(([, request]) => request.ask === "reboot")).toBe(false);
  await user.click(dialog().getByRole("button", { name: "Restart device" }));
  expect(ask.mock.calls.some(([, request]) => request.ask === "reboot")).toBe(true);
});

it("shows each connection state in words", async () => {
  const { now } = await start({});
  for (const [phase, text] of [["searching", "No answer yet"], ["connecting", "Connecting"], ["reconnecting", "Reconnecting"], ["removed", "Pairing was removed on the device"]] as const) {
    now({ links: { "lubuntu-chromebook": { ...connected, phase, via: null } } });
    expect(screen.getByText(text)).toBeTruthy();
  }
  now({ links: { "lubuntu-chromebook": { ...connected, via: { ...cable, kind: "wifi" } } } });
  expect(screen.getByText("Connected, Wi-Fi")).toBeTruthy();
});

it("lists files, explains a refusal and offers to replace", async () => {
  const repeatTransfer = vi.fn(async () => {});
  const { user, now } = await start({
    repeatTransfer,
    ask: async (_id, request) => {
      if (request.ask === "info") return { reply: "info", ...info };
      if (request.ask === "list" && request.path === ".") return { reply: "list", path: "/home/me", parent: null, cut: false, entries: [{ name: "private", folder: true, size: 0, modified: 1 }, { name: "a.txt", folder: false, size: 2048, modified: 1 }] };
      return { reply: "problem", code: "not-allowed", detail: "" };
    },
  }, { links: { "lubuntu-chromebook": connected } });
  await user.click(button("Open Lubuntu Chromebook"));
  await user.click(screen.getByRole("radio", { name: "Files" }));
  expect(await screen.findByText("2.0 KB")).toBeTruthy();
  now({ links: { "lubuntu-chromebook": connected }, transfers: [{ id: 7, deviceId: "lubuntu-chromebook", name: "b.txt", upload: true, at: 0, size: 5, state: "exists", code: "", saved: "" }] });
  await user.click(button("Replace it"));
  expect(repeatTransfer).toHaveBeenCalledWith(7, true);
  await user.click(button("private"));
  expect((await screen.findByRole("alert")).textContent).toContain("doesn't allow");
});

it("turns off searching where the user doesn't want it", async () => {
  const { user, search } = await start({});
  await user.click(button("Settings"));
  await user.click(screen.getByRole("checkbox", { name: "Wi-Fi" }));
  expect(search).toHaveBeenLastCalledWith(true, false);
});

it("writes sizes and times people can read", () => {
  expect([bytes(1), bytes(900), bytes(2048), bytes(15e9)]).toEqual(["1 byte", "900 bytes", "2.0 KB", "14 GB"]);
  expect([duration(59), duration(3700), duration(90000)]).toEqual(["0 min", "1 h 1 min", "1 d 1 h"]);
});
