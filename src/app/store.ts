import { createContext, useContext, useSyncExternalStore } from "react";
import { explain, type Backend, type Platform, type Reach } from "../backend";
import { noRemote, type Ask, type RemoteState, type Reply } from "../backend/remote";
import { MAX_ACTIVITY, newId, starterData, type Workstation } from "../core/model";
import { readStored } from "../core/stored";

export interface Toast {
  id: string;
  text: string;
  problem: boolean;
}
export type Status = { state: "checking" } | { state: Reach; at: string };

export interface AppState {
  phase: "loading" | "ready" | "failed";
  failure: string;
  data: Workstation;
  platform: Platform;
  /** Results of connection checks. Not saved: they are out of date by the next start. */
  status: Record<string, Status>;
  toasts: Toast[];
  remote: RemoteState;
  /** Something about the saved data that the user should know. Stays until closed. */
  notice: string;
  unsaved: boolean;
}

interface Event {
  text: string;
  deviceId?: string | null;
  projectId?: string | null;
}

export class Store {
  private listeners = new Set<() => void>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private saving: Promise<void> = Promise.resolve();
  state: AppState = {
    phase: "loading", failure: "", data: starterData(""), platform: { os: "", dataDir: "", version: "" },
    status: {}, toasts: [], remote: noRemote(), notice: "", unsaved: false,
  };

  constructor(readonly backend: Backend) {
    backend.onClose(() => this.flush());
    backend.remote.onChange((remote) => this.set({ remote }));
  }

  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  };
  snapshot = () => this.state;
  private set(change: Partial<AppState>) {
    this.state = { ...this.state, ...change };
    for (const listener of this.listeners) listener();
  }

  async load() {
    this.set({ phase: "loading" });
    try {
      const platform = await this.backend.platform();
      const text = await this.backend.loadState(false);
      if (text === null) {
        this.set({ phase: "ready", platform, data: starterData(platform.os), remote: await this.backend.remote.state() });
        return this.save();
      }
      const main = readStored(text);
      if (main.ok) {
        if (main.dropped) await this.backend.keepCopy();
        const notice = main.dropped
          ? `${main.dropped} saved ${main.dropped === 1 ? "item" : "items"} couldn't be read. The original file was kept in the data folder.` : "";
        return this.set({ phase: "ready", platform, data: main.data, notice, remote: await this.backend.remote.state() });
      }
      if (main.reason === "newer") return this.set({ phase: "failed", platform, failure: explain({ code: "newer-data" }) });

      await this.backend.keepCopy();
      const backup = await this.backend.loadState(true);
      const older = backup === null ? null : readStored(backup);
      const restored = older?.ok ? older.data : null;
      this.set({
        phase: "ready", platform, data: restored ?? starterData(platform.os),
        notice: restored
          ? "Your saved data was damaged, so the previous save was restored. The damaged file was kept in the data folder."
          : "Your saved data was damaged and there was no backup, so the app started fresh. The damaged file was kept in the data folder.",
      });
      return this.save();
    } catch (problem) {
      this.set({ phase: "failed", failure: explain(problem) });
    }
  }

  /** Asks a connected device something. A problem it reports becomes an error, like any other. */
  async ask<K extends Reply["reply"]>(deviceId: string, request: Ask, expected: K): Promise<Extract<Reply, { reply: K }>> {
    const reply = await this.backend.remote.ask(deviceId, request);
    if (reply.reply === "problem") throw reply;
    if (reply.reply !== expected) throw { code: "failed", detail: "The device answered something else." };
    return reply as Extract<Reply, { reply: K }>;
  }

  /** Changes the data and saves it. An event also appears under recent activity. */
  update(change: (data: Workstation) => Workstation, event?: Event | null, delay = 0) {
    let data = change(this.state.data);
    if (event) {
      const entry = { id: newId(), at: new Date().toISOString(), text: event.text, deviceId: event.deviceId ?? null, projectId: event.projectId ?? null };
      data = { ...data, activity: [entry, ...data.activity].slice(0, MAX_ACTIVITY) };
    }
    this.set({ data, unsaved: true });
    clearTimeout(this.timer);
    if (delay) this.timer = setTimeout(() => void this.save(), delay);
    else void this.save();
  }

  /** Saves one after the other, always with the latest data. */
  private save(): Promise<void> {
    clearTimeout(this.timer);
    this.timer = undefined;
    this.saving = this.saving.then(async () => {
      const { data } = this.state;
      try {
        await this.backend.saveState(JSON.stringify(data, null, 2));
        if (this.state.data === data) this.set({ unsaved: false });
      } catch (problem) {
        this.set({ unsaved: true });
        this.toast(explain(problem), true);
      }
    });
    return this.saving;
  }

  /** Finishes any waiting save. Launching reads the saved file, so it comes after this. */
  async flush() {
    if (this.state.phase === "ready" && (this.timer || this.state.unsaved)) await this.save();
    await this.saving;
  }

  toast(text: string, problem = false) {
    // The same message again replaces the old one instead of piling up.
    const toasts = this.state.toasts.filter((toast) => toast.text !== text).slice(-2);
    this.set({ toasts: [...toasts, { id: newId(), text, problem }] });
  }
  dismiss(id: string) {
    this.set({ toasts: this.state.toasts.filter((toast) => toast.id !== id) });
  }
  closeNotice() {
    this.set({ notice: "" });
  }

  /** Runs something that can fail, and says why if it does. */
  async attempt<T>(action: () => Promise<T>): Promise<T | undefined> {
    try {
      return await action();
    } catch (problem) {
      this.toast(explain(problem), true);
      return undefined;
    }
  }

  launch = (id: string) =>
    this.attempt(async () => {
      const shortcut = this.state.data.shortcuts.find((item) => item.id === id);
      await this.flush();
      await this.backend.launchShortcut(id);
      this.update((data) => data, { text: `Opened ${shortcut?.name}`, deviceId: shortcut?.deviceId });
      this.toast(`Opened ${shortcut?.name}`);
    });

  openProject = (id: string, inEditor: boolean) =>
    this.attempt(async () => {
      const project = this.state.data.projects.find((item) => item.id === id);
      await this.flush();
      await this.backend.openProject(id, inEditor);
      if (inEditor) this.update((data) => data, { text: `Opened ${project?.name} in the editor`, projectId: id, deviceId: project?.deviceId });
    });

  async check(id: string) {
    const show = (status: Status | undefined) => {
      const all = { ...this.state.status };
      if (status) all[id] = status;
      else delete all[id];
      this.set({ status: all });
    };
    show({ state: "checking" });
    await this.attempt(async () => {
      await this.flush();
      const state = await this.backend.checkDevice(id);
      show({ state, at: new Date().toISOString() });
    });
    if (this.state.status[id]?.state === "checking") show(undefined);
  }
  /** An old result says nothing about a new address. */
  forgetStatus(id: string) {
    const { [id]: _, ...status } = this.state.status;
    this.set({ status });
  }
}

export const StoreContext = createContext<Store | null>(null);

export function useStore(): Store {
  const store = useContext(StoreContext);
  if (!store) throw new Error("The store is missing.");
  return store;
}
export function useAppState(): AppState {
  const store = useStore();
  return useSyncExternalStore(store.subscribe, store.snapshot);
}
