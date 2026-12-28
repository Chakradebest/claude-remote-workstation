import { Bluetooth, CircleHelp, Download, ChevronRight, Cpu, Globe, LayoutGrid, LogOut, Moon, Network, Power, Radar, RotateCcw, Router, Search, Settings as SettingsIcon, Wifi } from "lucide-react";
import { useEffect, useState } from "react";
import { Button, Confirm, Menu } from "../../src/ui";
import { get, post, type Health, type Network as Networks } from "./api";
import type { Go } from "./main";
import { Own, useAnswer } from "./parts";

interface App { id: string; name: string; about: string; group: string }
const TOOLS = [
  { page: "wifi", name: "Wi-Fi", text: "Networks nearby, and joining one", icon: Wifi }, { page: "network", name: "Network", text: "Check the connection step by step", icon: Network },
  { page: "bluetooth", name: "Bluetooth", text: "Devices that show themselves", icon: Bluetooth }, { page: "hardware", name: "Hardware", text: "What is inside and plugged in", icon: Cpu },
  { page: "inventory", name: "Discovery", text: "Devices in an approved network", icon: Radar }, { page: "website", name: "Website", text: "Certificate and security of a site", icon: Globe },
] as const;
const POWER = { restart: ["Restart this computer?", "Restart", "Everything that is open closes, and unsaved work is lost."], off: ["Shut down this computer?", "Shut down", "Everything that is open closes, and unsaved work is lost."], leave: ["Log out?", "Log out", "Everything that is open closes. At the login screen you can also choose Lubuntu as the session."] } as const;

export function PowerMenu() {
  const [asking, setAsking] = useState<keyof typeof POWER | null>(null);
  const [error, setError] = useState("");
  const act = (value: string) => post("control", { set: "power", value }).then(() => setError(""), (problem) => setError((problem as Error).message));
  return (
    <>
      {error && <p className="field-error" role="alert">{error}</p>}
      <Menu label="Power" icon={Power} items={[
        { label: "Sleep", icon: Moon, onSelect: () => void act("sleep") }, { label: "Restart", icon: RotateCcw, onSelect: () => setAsking("restart") },
        { label: "Shut down", icon: Power, onSelect: () => setAsking("off") }, { label: "Log out", icon: LogOut, onSelect: () => setAsking("leave") },
      ]} />
      {asking && <Confirm title={POWER[asking][0]} action={POWER[asking][1]} onClose={() => setAsking(null)} onConfirm={() => void act(asking)}>{POWER[asking][2]}</Confirm>}
    </>
  );
}

function AppIcon({ app }: { app: App }) {
  const [missing, setMissing] = useState(false);
  return missing ? <span className="app-letter" aria-hidden>{app.name.slice(0, 1).toUpperCase()}</span> : <img src={`/icon/${encodeURIComponent(app.id)}`} alt="" width={48} height={48} loading="lazy" onError={() => setMissing(true)} />;
}

export function HomePage({ go }: { go: Go }) {
  const apps = useAnswer<{ apps: App[]; offers: string[] }>("apps");
  const network = useAnswer<Networks>("network");
  const [health, setHealth] = useState<Health | null>(null);
  const [now, setNow] = useState(new Date());
  const [query, setQuery] = useState("");
  const [error, setError] = useState("");
  const { load } = network;
  const again = apps.load;
  useEffect(() => {
    const look = () => { setNow(new Date()); void load(); void again(); void get<Health>("health").then(setHealth, () => {}); };
    look();
    const timer = setInterval(look, 10000);
    return () => clearInterval(timer);
  }, [load, again]);
  const start = (app: { id: string }) => post("apps/start", { id: app.id }).then(() => { setError(""); setQuery(""); }, (problem) => setError((problem as Error).message));
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = (apps.data?.apps ?? []).filter((app) => words.every((word) => `${app.name} ${app.about} ${app.group}`.toLowerCase().includes(word)));
  const groups = [...new Set(shown.map((app) => app.group))].sort((a, b) => Number(a === "Settings") - Number(b === "Settings") || a.localeCompare(b));
  // The browser first: Brave if it is here, otherwise the one that is.
  const pick = (...ids: string[]) => ids.map((id) => apps.data?.apps.find((app) => app.id === id) ?? apps.data?.apps.find((app) => app.id.startsWith(id))).find(Boolean);
  const named = (app: App | undefined, name: string) => app && { ...app, name };
  const pinned = [pick("brave", "com.brave"), pick("firefox"), named(pick("pcmanfm-qt"), "Files"), named(pick("qterminal"), "Terminal")].filter((app): app is App => Boolean(app));
  const router = pick("routerdeck", "RouterDeck");
  const canGetRouter = apps.data?.offers.includes("routerdeck");
  const hour = now.getHours();
  const up = network.data?.interfaces.filter((port) => port.up) ?? [];
  const repair = network.data?.repair;
  const battery = health?.battery;
  const weak = battery && battery.percent <= 5;
  return (
    <>
      <section className="home-top">
      <Own name="flag" className="home-flag" />
      <header className="home-head">
        <div className="home-time">
          <span className="brand"><Own name="start" />HackOS</span>
          <time>{now.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })}</time>
          <h1>{hour < 5 ? "Good night" : hour < 12 ? "Good morning" : hour < 18 ? "Good afternoon" : "Good evening"}</h1>
          <p>{now.toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" })}</p>
        </div>
        <PowerMenu />
      </header>
      <ul className="home-status">
        <li><button type="button" className="status" data-tone={up.length ? "good" : "none"} onClick={() => go(up.length ? "network" : "wifi")}>{up.length ? `Connected by ${[...new Set(up.map((port) => port.kind))].join(" and ")}` : "Not connected"}</button></li>
        {up.length > 0 && repair?.state === "portal" && <li><button type="button" className="status" data-tone="part" onClick={() => void post("signin").catch((problem) => setError((problem as Error).message))}>This network wants you to sign in. Open its page</button></li>}
        {up.length > 0 && (repair?.state === "names" || repair?.state === "internet") && <li><button type="button" className="status" data-tone="bad" onClick={() => go("network")}>{repair.state === "names" ? "Websites can't be found. See why" : "No internet on this network. See why"}</button></li>}
        {battery && <li><button type="button" className="status" data-tone={weak ? "bad" : "good"} onClick={() => go("dashboard")}>{weak ? `Battery ${battery.percent}%. Keep the charger plugged in` : `Battery ${battery.percent}%`}</button></li>}
        {health && health.failed.length > 0 && <li><button type="button" className="status" data-tone="part" onClick={() => go("dashboard")}>{health.failed.length} {health.failed.length === 1 ? "service needs" : "services need"} attention</button></li>}
      </ul>

      {!words.length && (pinned.length > 0 || apps.data?.offers.includes("brave")) && (
        <ul className="pinned" aria-label="Favorites">
          {pinned.map((app) => <li key={app.id}><button type="button" onClick={() => void start(app)}><AppIcon app={app} /><span>{app.name}</span></button></li>)}
          <li><button type="button" onClick={() => go("market")}><Own name="store"><LayoutGrid aria-hidden /></Own><span>Get apps</span></button></li>
          <li><button type="button" onClick={() => go("settings")}><Own name="settings"><SettingsIcon aria-hidden /></Own><span>Settings</span></button></li>
          {apps.data?.offers.includes("brave") && <li><button type="button" onClick={() => void start({ id: "get-brave" })}><Download aria-hidden /><span>Get Brave<small>The browser. Needs internet and your password</small></span></button></li>}
        </ul>
      )}
      </section>
      <section className="home-card">
      <h2>Tools</h2>
      <ul className="tools">
        {TOOLS.map(({ page, name, text, icon: Icon }) => <li key={page}><button type="button" onClick={() => go(page)}><Icon aria-hidden /><span><strong>{name}</strong><small>{text}</small></span><ChevronRight aria-hidden /></button></li>)}
        {(router || canGetRouter) && <li><button type="button" onClick={() => void start({ id: router ? router.id : "get-routerdeck" })}>{router ? <Router aria-hidden /> : <Download aria-hidden />}<span><strong>Routers</strong><small>{router ? "Set up and protect them with RouterDeck" : "Get RouterDeck. Needs internet and your password"}</small></span><ChevronRight aria-hidden /></button></li>}
        <li><button type="button" onClick={() => go("help")}><CircleHelp aria-hidden /><span><strong>Help</strong><small>How everything works</small></span><ChevronRight aria-hidden /></button></li>
      </ul>
      </section>

      <section className="home-card">
      <div className="apps-head">
        <h2>Applications</h2>
        <label className="search"><Search aria-hidden /><input type="search" placeholder="Search applications" aria-label="Search applications" value={query} onChange={(e) => setQuery(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && shown[0]) void start(shown[0]); }} /></label>
      </div>
      {(error || apps.error) && <p className="field-error" role="alert">{error || apps.error}</p>}
      {apps.data && !shown.length && <p>Nothing matches “{query}”. <Button look="quiet" onClick={() => setQuery("")}>Show all</Button></p>}
      {groups.map((group) => (
        <section key={group} className="app-group">
          <h3>{group}</h3>
          <ul>{shown.filter((app) => app.group === group).map((app) => <li key={app.id}><button type="button" title={app.about} onClick={() => void start(app)}><AppIcon app={app} /><span>{app.name}</span></button></li>)}</ul>
        </section>
      ))}
      </section>
    </>
  );
}
