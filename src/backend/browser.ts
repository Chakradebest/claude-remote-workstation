import type { Backend } from "./index";
import { noRemote } from "./remote";

/** Stands in for the Rust side during design work and tests. It can't start anything. */
export function browserBackend(storage: Storage = localStorage): Backend {
  const unavailable = () => Promise.reject({ code: "browser-only", detail: "" });
  return {
    remote: {
      state: async () => noRemote(),
      onChange: () => {},
      search: async () => {},
      pair: unavailable, unpair: unavailable, ask: unavailable, diagnose: unavailable, upload: unavailable, download: unavailable,
      stopTransfer: unavailable, repeatTransfer: unavailable, clearTransfers: unavailable,
      openTerminal: unavailable, writeTerminal: unavailable, resizeTerminal: unavailable, closeTerminal: unavailable,
    },
    platform: async () => ({ os: navigator.userAgent.includes("Windows") ? "windows" : "linux", dataDir: "Browser preview", version: "preview" }),
    loadState: async (backup) => storage.getItem(backup ? "backup" : "workstation"),
    saveState: async (text) => storage.setItem("workstation", text),
    keepCopy: async () => {
      storage.setItem("kept", storage.getItem("workstation") ?? "");
      return "kept";
    },
    programsFound: async (programs) => programs.map(() => false),
    launchShortcut: unavailable,
    openProject: unavailable,
    checkDevice: unavailable,
    exportProfiles: unavailable,
    importProfiles: unavailable,
    pickFolder: unavailable,
    pickProgram: unavailable,
    setTheme: async () => {},
    onClose: () => {},
  };
}
