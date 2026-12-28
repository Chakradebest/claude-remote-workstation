import { Activity, Bluetooth, CircleHelp, ClipboardCheck, Cpu, FileText, Globe, House, KeyRound, LayoutGrid, Network, Radar, Settings as SettingsIcon, Wifi } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { applyLook } from "../../src/app/themes";
import { defaultSettings, type Settings } from "../../src/core/model";
import "../../src/styles/tokens.css";
import "../../src/styles/app.css";
import "./multitool.css";
import { get, type Overview } from "./api";
import { HelpPage } from "./help";
import { HomePage } from "./home";
import { MarketPage, saveLook, wallpaper } from "./market";
import { SavedPage } from "./saved";
import { AssessmentsPage, BluetoothPage, DashboardPage, HardwarePage, InventoryPage, NetworkPage, ReportsPage, SettingsPage, WebsitePage, WifiPage } from "./pages";
import { WorkProvider, prepare, useAnswer, useWork } from "./parts";

const PAGES = [
  { id: "home", label: "Home", icon: House }, { id: "market", label: "Get apps", icon: LayoutGrid },
  { id: "dashboard", label: "Dashboard", icon: Activity, first: true }, { id: "hardware", label: "Hardware", icon: Cpu }, { id: "wifi", label: "Wi-Fi", icon: Wifi, first: true }, { id: "saved", label: "Saved Wi-Fi", icon: KeyRound }, { id: "bluetooth", label: "Bluetooth", icon: Bluetooth },
  { id: "network", label: "Network", icon: Network }, { id: "inventory", label: "Discovery", icon: Radar, first: true }, { id: "website", label: "Website", icon: Globe },
  { id: "assessments", label: "Assessments", icon: ClipboardCheck }, { id: "reports", label: "Reports", icon: FileText }, { id: "help", label: "Help", icon: CircleHelp, first: true }, { id: "settings", label: "Settings", icon: SettingsIcon },
] as const satisfies readonly { id: string; label: string; icon: unknown; first?: boolean }[];
type Page = (typeof PAGES)[number]["id"];
export type Go = (page: Page) => void;

function load(): Settings {
  try {
    const kept = JSON.parse(localStorage.getItem("look") ?? "{}");
    // The former standard theme becomes the new one, once. Any other choice stays.
    if (!localStorage.getItem("hackos") && kept.theme === "fjord") delete kept.theme;
    localStorage.setItem("hackos", "1");
    return { ...defaultSettings(), mode: "light", theme: "hackos", ...kept };
  } catch {
    return { ...defaultSettings(), mode: "light", theme: "hackos" };
  }
}

function App() {
  const [page, setPage] = useState<Page>("dashboard");
  const [desktop, setDesktop] = useState(false);
  useEffect(() => void get<Overview>("overview").then((overview) => { if (overview.desktop) { setDesktop(true); setPage("home"); } }, () => {}), []);
  const [settings, setSettings] = useState(load);
  const [dark, setDark] = useState(() => matchMedia("(prefers-color-scheme: dark)").matches);
  const { job } = useWork();
  const { data: papers } = useAnswer<string[]>(desktop ? "wallpapers" : null);
  const main = useRef<HTMLElement>(null);
  useEffect(() => {
    const media = matchMedia("(prefers-color-scheme: dark)");
    const update = () => setDark(media.matches);
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, []);
  useLayoutEffect(() => {
    applyLook(settings, "linux", dark);
    document.documentElement.dataset.look = settings.theme;
    localStorage.setItem("look", JSON.stringify({ mode: settings.mode, theme: settings.theme }));
  }, [settings, dark]);
  // The file wins at the start: it may have come from another computer.
  const [started, setStarted] = useState(false);
  useEffect(() => void get<Partial<Settings> & { wallpaper?: string | null } | null>("look").then((look) => {
    if (look) {
      if (look.wallpaper != null) localStorage.setItem("wallpaper", look.wallpaper);
      setSettings((before) => ({ ...before, mode: look.mode ?? before.mode, theme: look.theme ?? before.theme }));
    }
    setStarted(true);
  }, () => {}), []);
  useEffect(() => { if (started) saveLook(); }, [started, settings]);
  useEffect(() => void main.current?.scrollTo(0, 0), [page]);
  const go: Go = setPage;
  const picture = page === "home" ? wallpaper(papers) : "";
  return (
    <>
      {picture && <div className="paper" style={{ backgroundImage: `url("/wallpaper/${encodeURIComponent(picture)}")` }} />}
      <nav className="sidebar pane" aria-label="Main"><ul>
        {PAGES.filter((item) => desktop || (item.id !== "home" && item.id !== "market")).map(({ id, label, icon: Icon, ...rest }) => <li key={id} className={"first" in rest ? "first" : undefined}><button type="button" aria-current={page === id ? "page" : undefined} title={label} onClick={() => go(id)}><Icon aria-hidden /><span>{label}</span>{job?.state === "running" && job.kind === id && <i className="busy" aria-label="Running" />}</button></li>)}
      </ul></nav>
      <main ref={main}><div className={`page appear${picture ? " on-picture" : ""}`} key={page}>
        {page === "home" && <HomePage go={go} />}
        {page === "market" && <MarketPage />}
        {page === "dashboard" && <DashboardPage go={go} />}
        {page === "hardware" && <HardwarePage />}
        {page === "wifi" && <WifiPage />}
        {page === "saved" && <SavedPage go={go} />}
        {page === "bluetooth" && <BluetoothPage />}
        {page === "network" && <NetworkPage />}
        {page === "inventory" && <InventoryPage go={go} />}
        {page === "website" && <WebsitePage go={go} />}
        {page === "assessments" && <AssessmentsPage />}
        {page === "reports" && <ReportsPage />}
        {page === "help" && <HelpPage go={go} />}
        {page === "settings" && <SettingsPage settings={settings} set={(change) => setSettings({ ...settings, ...change })} />}
      </div></main>
    </>
  );
}

prepare("overview", "hardware", "network", "records", "apps", "assessments", "bluetooth", "control", "wifi/saved");
createRoot(document.getElementById("root")!).render(<WorkProvider><App /></WorkProvider>);
