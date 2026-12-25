import { AppWindow, Cpu, Folder, MonitorSmartphone, Settings as SettingsIcon, TriangleAlert, X } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { AppsPage } from "../features/apps";
import { DevicePage, type DeviceTab } from "../features/device-page";
import { DevicesPage } from "../features/devices";
import { HardwarePage } from "../features/hardware";
import { ProjectsPage } from "../features/projects";
import { SettingsPage } from "../features/settings";
import { Button, IconButton } from "../ui";
import { useAppState, useStore, type Toast } from "./store";
import { applyLook } from "./themes";

const PAGES = [
  { id: "devices", label: "Devices", icon: MonitorSmartphone },
  { id: "projects", label: "Projects", icon: Folder },
  { id: "apps", label: "Apps", icon: AppWindow },
  { id: "hardware", label: "Hardware", icon: Cpu },
  { id: "settings", label: "Settings", icon: SettingsIcon },
] as const;
/** "device" is one device's own page, reached from Devices. */
export type Page = (typeof PAGES)[number]["id"] | "device";
export interface Extra {
  tab?: DeviceTab;
  path?: string;
}

function useLook() {
  const { backend } = useStore();
  const { data: { settings }, platform } = useAppState();
  const query = "(prefers-color-scheme: dark)";
  const [systemDark, setSystemDark] = useState(() => matchMedia(query).matches);
  useEffect(() => {
    const media = matchMedia(query);
    const update = () => setSystemDark(media.matches);
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, []);
  useLayoutEffect(() => applyLook(settings, platform.os, systemDark), [settings, platform.os, systemDark]);
  useEffect(() => void backend.setTheme(settings.mode).catch(() => {}), [backend, settings.mode]);
}

export function App() {
  const store = useStore();
  const { phase, failure, notice, toasts, data: { settings } } = useAppState();
  const [place, setPlace] = useState<{ page: Page; id?: string } & Extra>({ page: "devices" });
  const main = useRef<HTMLElement>(null);
  useLook();
  useEffect(() => {
    if (phase === "ready") void store.backend.remote.search(settings.searchEthernet, settings.searchWifi);
  }, [store, phase, settings.searchEthernet, settings.searchWifi]);
  const go = (page: Page, id?: string, extra: Extra = {}) => {
    setPlace({ page, id, ...extra });
    if (page !== place.page) main.current?.scrollTo(0, 0);
  };

  useEffect(() => {
    const keys = (event: KeyboardEvent) => {
      if (document.querySelector("dialog[open]")) return;
      const typing = (event.target as Element).matches?.("input, textarea, select");
      const page = (event.ctrlKey || event.metaKey) && !event.altKey && PAGES[Number(event.key) - 1];
      if (page) {
        event.preventDefault();
        setPlace({ page: page.id });
        main.current?.scrollTo(0, 0);
      } else if (event.key === "/" && !typing) {
        event.preventDefault();
        setPlace({ page: "devices" });
        requestAnimationFrame(() => document.querySelector<HTMLElement>(".search input")?.focus());
      }
    };
    window.addEventListener("keydown", keys);
    return () => window.removeEventListener("keydown", keys);
  }, []);

  if (phase === "loading") return <div className="whole" role="status">Opening your workstation</div>;
  if (phase === "failed") {
    return (
      <div className="whole" role="alert">
        <TriangleAlert aria-hidden />
        <h1>Your data couldn't be opened</h1>
        <p>{failure}</p>
        <p className="hint">Nothing was changed.</p>
        <Button look="primary" onClick={() => void store.load()}>Try again</Button>
      </div>
    );
  }
  return (
    <>
      <nav className="sidebar pane" aria-label="Main">
        <ul>
          {PAGES.map(({ id, label, icon: Icon }, index) => (
            <li key={id}>
              <button type="button" aria-current={place.page === id || (place.page === "device" && id === "devices") ? "page" : undefined} title={`${label} (Ctrl+${index + 1})`} onClick={() => go(id)}>
                <Icon aria-hidden /><span>{label}</span>
              </button>
            </li>
          ))}
        </ul>
      </nav>
      <main ref={main}>
        <div className="page">
          {notice && <div className="notice" role="alert"><TriangleAlert aria-hidden /><p>{notice}</p><IconButton label="Close message" icon={X} onClick={() => store.closeNotice()} /></div>}
          {place.page === "devices" && <DevicesPage go={go} />}
          {place.page === "device" && place.id && <DevicePage key={place.id} id={place.id} tab={place.tab} path={place.path} go={go} />}
          {place.page === "projects" && <ProjectsPage selected={place.id} select={(id) => go("projects", id)} go={go} />}
          {place.page === "apps" && <AppsPage />}
          {place.page === "hardware" && <HardwarePage focus={place.id} go={go} />}
          {place.page === "settings" && <SettingsPage />}
        </div>
      </main>
      <div className="toasts" role="status" aria-live="polite">
        {toasts.map((toast) => <ToastView key={toast.id} toast={toast} />)}
      </div>
    </>
  );
}

function ToastView({ toast }: { toast: Toast }) {
  const store = useStore();
  const [held, setHeld] = useState(false);
  useEffect(() => {
    // Problems stay until they are read and closed.
    if (held || toast.problem) return;
    const timer = setTimeout(() => store.dismiss(toast.id), 4000);
    return () => clearTimeout(timer);
  }, [held, store, toast]);
  return (
    <div className="toast pane" data-problem={toast.problem} onPointerEnter={() => setHeld(true)} onPointerLeave={() => setHeld(false)}>
      {toast.problem && <TriangleAlert aria-hidden />}
      <p>{toast.text}</p>
      <IconButton label="Close message" icon={X} onClick={() => store.dismiss(toast.id)} />
    </div>
  );
}
