import type { Backend } from "./index";

/** Stands in for the Rust side during design work and tests. It can't start anything. */
export function browserBackend(storage: Storage = localStorage): Backend {
  const unavailable = () => Promise.reject({ code: "browser-only", detail: "" });
  return {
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
