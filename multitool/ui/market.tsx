import { BadgeCheck, Search, Trash2 } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Button, Confirm, Dialog, PageHeader, Segmented } from "../../src/ui";
import { post } from "./api";
import { Own, useAnswer } from "./parts";

type From = "flathub" | "ubuntu";
interface Item { id: string; name: string; about: string; by?: string; verified?: boolean; free?: boolean }
interface State { ready: boolean; free: number | null; flathub: { id: string; name: string }[]; ubuntu: (Item & { installed: boolean })[] }
interface Details { download: number; size: number; shared: number; old: boolean; allowed: string[] }
type Chosen = { from: From; item: Item };

const GROUPS = [["", "Popular"], ["game", "Games"], ["network", "Internet"], ["audiovideo", "Music and video"], ["graphics", "Pictures"], ["office", "Office"], ["education", "Learning"], ["development", "Coding"], ["utility", "Tools"]] as const;
const amount = (bytes: number) => (bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(bytes / 1e6))} MB`);

function Picture({ from, item }: Chosen) {
  const [missing, setMissing] = useState(false);
  return missing ? <span className="app-letter" aria-hidden>{item.name.slice(0, 1).toUpperCase()}</span> : <img src={`/shelf/${from}/${item.id}`} alt="" width={48} height={48} loading="lazy" onError={() => setMissing(true)} />;
}

/** What it needs and may do, before anything is downloaded. */
function InstallDialog({ from, item, free, onClose, onInstall }: Chosen & { free: number | null; onClose: () => void; onInstall: () => void }) {
  const [details, setDetails] = useState<Details | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    if (from === "flathub") void post<Details>("market/ask", { id: item.id }).then(setDetails, (problem) => setError((problem as Error).message));
  }, [from, item.id]);
  const needs = details ? details.size + details.shared : 0;
  // A full disk stops the whole system, so some of it always stays free.
  const full = free !== null && needs + 400e6 > free;
  return (
    <Dialog title={`Install ${item.name}?`} onClose={onClose} onSubmit={onInstall} footer={<><Button onClick={onClose}>Cancel</Button><Button look="primary" type="submit" disabled={from === "flathub" && (!details || full)}>Install</Button></>}>
      <p>{item.about}</p>
      {error && <p className="field-error" role="alert">{error}</p>}
      {from === "ubuntu" ? <p className="hint">From Ubuntu itself or its makers. A window opens, asks for your password and shows the progress.</p> : details ? (
        <dl className="wide">
          <div><dt>Space</dt><dd>{amount(details.size)}{details.shared > 0 && <small>And about {amount(details.shared)} of shared parts, which other applications use too</small>}{free !== null && <small>{amount(free)} is free</small>}</dd></div>
          <div><dt>Made by</dt><dd>{item.by || "Unknown"}<small>{item.verified ? "Flathub confirmed that it comes from its makers" : "Flathub hasn't confirmed who published it"}</small></dd></div>
          <div><dt>It may</dt><dd>{details.allowed.length ? details.allowed.map((text) => <span key={text} className="line">{text}</span>) : "Nothing outside its own space"}</dd></div>
        </dl>
      ) : !error && <p className="hint">Looking up its size</p>}
      {details?.old && <p className="hint">It uses old parts that no longer get security updates.</p>}
      {details && full && <p className="field-error" role="alert">There isn't enough free space. Remove something first, or choose a small application from Ubuntu.</p>}
    </Dialog>
  );
}

export function MarketPage() {
  const { data: state, load } = useAnswer<State>("market");
  const [from, setFrom] = useState<"flathub" | "ubuntu" | "mine">("flathub");
  const [group, setGroup] = useState("");
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<{ apps: Item[]; more: boolean; page: number } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [installing, setInstalling] = useState<Chosen | null>(null);
  const [removing, setRemoving] = useState<Chosen | null>(null);
  const [opened, setOpened] = useState("");
  const turn = useRef(0);

  const look = useCallback(async (page: number) => {
    const mine = ++turn.current;
    setBusy(true);
    try {
      const next = await post<{ apps: Item[]; more: boolean }>("market/ask", { query, group, page });
      if (mine !== turn.current) return;
      setFound((before) => ({ page, more: next.more, apps: page > 1 && before ? [...before.apps, ...next.apps.filter((item) => !before.apps.some((other) => other.id === item.id))] : next.apps }));
      setError("");
    } catch (problem) {
      if (mine === turn.current) setError((problem as Error).message);
    }
    if (mine === turn.current) setBusy(false);
  }, [query, group]);
  // Waits until typing has paused.
  useEffect(() => {
    if (from !== "flathub") return;
    const timer = setTimeout(() => void look(1), query ? 450 : 0);
    return () => clearTimeout(timer);
  }, [look, from, query]);
  // The window that installs is another program, so its result shows by looking again.
  useEffect(() => {
    const timer = setInterval(() => void load(), 4000);
    return () => clearInterval(timer);
  }, [load]);

  const act = (chosen: Chosen, action: "install" | "remove" | "open") => void post("market/act", { from: chosen.from, id: chosen.item.id, action }).then(() => {
    setError("");
    setOpened(action === "open" ? "" : `A window opened for ${chosen.item.name}. Follow it there.`);
  }, (problem) => setError((problem as Error).message));
  const has = (chosen: Chosen) => (chosen.from === "flathub" ? state?.flathub.some((item) => item.id === chosen.item.id) : state?.ubuntu.some((item) => item.id === chosen.item.id && item.installed));

  const mine: Chosen[] = [...(state?.flathub ?? []).map((item) => ({ from: "flathub" as const, item: { ...item, about: "From Flathub" } })), ...(state?.ubuntu ?? []).filter((item) => item.installed).map((item) => ({ from: "ubuntu" as const, item }))];
  const words = query.toLowerCase();
  // The small version of the same application comes first, and alone.
  const small: Chosen[] = from === "flathub" && words ? (state?.ubuntu ?? []).filter((item) => item.name.toLowerCase().includes(words)).map((item) => ({ from: "ubuntu" as const, item: { ...item, about: `${item.about}. Needs little space` } })) : [];
  const shown: Chosen[] = from === "flathub" ? [...small, ...(found?.apps ?? []).filter((item) => !small.some((other) => other.item.name === item.name)).map((item) => ({ from, item }))] : (from === "mine" ? mine : (state?.ubuntu ?? []).map((item) => ({ from: "ubuntu" as const, item }))).filter(({ item }) => `${item.name} ${item.about}`.toLowerCase().includes(words));

  return (
    <>
      <PageHeader title="Get apps"><label className="search"><Search aria-hidden /><input type="search" placeholder="Search, such as LocalSend" aria-label="Search applications" value={query} onChange={(e) => setQuery(e.target.value)} /></label></PageHeader>
      <div className="shelf-head">
        <Segmented label="Source" value={from} onChange={(value) => { setFrom(value); setError(""); }} options={[{ value: "flathub", label: "All apps" }, { value: "ubuntu", label: "Small and quick" }, { value: "mine", label: `Added (${mine.length})` }]} />
        {state?.free != null && <span className="hint">{amount(state.free)} free</span>}
      </div>
      {from === "flathub" && !query && <ul className="chips" aria-label="Kinds">{GROUPS.map(([id, name]) => <li key={id}><button type="button" aria-pressed={group === id} onClick={() => setGroup(id)}>{name}</button></li>)}</ul>}
      {from === "ubuntu" && <p className="hint">Chosen for older computers. They need the least space.</p>}
      {state && !state.ready && <p>Installing works in HackOS only.</p>}
      {opened && <p className="status" data-tone="good" role="status">{opened}</p>}
      {error && from === "flathub" && !found && <Own name="problem" className="sticker" />}
      {error && <p className="field-error" role="alert">{error} {from === "flathub" && <Button look="quiet" onClick={() => void look(1)}>Try again</Button>}</p>}
      {busy && !found && <p className="hint" role="status">Asking Flathub</p>}
      <ul className={`shelf${busy && found ? " waiting" : ""}`}>
        {shown.map((chosen) => {
          const { item } = chosen;
          return (
            <li key={`${chosen.from}/${item.id}`}>
              <Picture {...chosen} />
              <div><strong>{item.name}{item.verified && <BadgeCheck role="img" aria-label="From its makers" />}</strong><small>{item.about}</small></div>
              {has(chosen) ? <span className="shelf-acts"><Button aria-label={`Open ${item.name}`} onClick={() => act(chosen, "open")}>Open</Button><Button look="quiet" icon={Trash2} aria-label={`Remove ${item.name}`} onClick={() => setRemoving(chosen)} /></span>
                : <Button aria-label={`Get ${item.name}`} disabled={!state?.ready} onClick={() => setInstalling(chosen)}>Get</Button>}
            </li>
          );
        })}
      </ul>
      {!busy && !error && !shown.length && (found || from !== "flathub") && <p>{from === "mine" && !query ? "Nothing added yet." : `Nothing matches “${query}”.`}</p>}
      {from === "flathub" && found?.more && shown.length > 0 && <Button disabled={busy} onClick={() => void look(found.page + 1)}>{busy ? "Loading" : "Show more"}</Button>}
      {installing && <InstallDialog {...installing} free={state?.free ?? null} onClose={() => setInstalling(null)} onInstall={() => { act(installing, "install"); setInstalling(null); }} />}
      {removing && <Confirm title={`Remove ${removing.item.name}?`} action="Remove" onClose={() => setRemoving(null)} onConfirm={() => act(removing, "remove")}>A window opens and removes it. Files you made with it stay. You can get it again any time.</Confirm>}
    </>
  );
}

/** Also kept in a file, so that a setup file for another computer has it. */
export const saveLook = () => void post("look", { ...JSON.parse(localStorage.getItem("look") ?? "{}"), wallpaper: localStorage.getItem("wallpaper") }).catch(() => {});

export function CopySection() {
  const [said, setSaid] = useState("");
  return (
    <section>
      <h2>Updates</h2>
      <p>Looks for updates of the system, its drivers, firmware and applications, and shows them before it installs any.</p>
      <Button onClick={() => void post("updates").then(() => setSaid("A window opened. Follow it there."), (problem) => setSaid((problem as Error).message))}>Check for updates</Button>
      <h2 className="next">Set up another computer</h2>
      <p>Makes one small file that turns another Lubuntu computer into the same HackOS: this look, these wallpapers and settings, and the applications you added. They are downloaded there from their makers.</p>
      <p className="hint">Passwords, Wi-Fi networks, sign-ins and your files are not in it.</p>
      <Button onClick={() => void post("copy").then(() => setSaid("A window opened. It says where the file is."), (problem) => setSaid((problem as Error).message))}>Make setup file</Button>
      {said && <p className="hint" role="status">{said}</p>}
    </section>
  );
}

/** The picture behind the home screen. Kept with the look of this window. */
export function wallpaper(names: string[] | null) {
  const chosen = localStorage.getItem("wallpaper") ?? names?.[0] ?? "";
  return names?.includes(chosen) ? chosen : "";
}
export function WallpaperSection() {
  const { data: names } = useAnswer<string[]>("wallpapers");
  const [changed, setChosen] = useState<string | null>(null);
  const chosen = changed ?? wallpaper(names);
  const choose = (name: string) => { localStorage.setItem("wallpaper", name); setChosen(name); saveLook(); };
  return (
    <section>
      <h2>Wallpaper</h2>
      <p className="hint">Shown behind Home. To add your own, put pictures in the folder Wallpapers, inside Pictures.</p>
      <fieldset className="papers"><legend className="hidden">Wallpaper</legend>
        {["", ...(names ?? [])].map((name) => <label key={name}><input type="radio" name="wallpaper" checked={chosen === name} onChange={() => choose(name)} />{name ? <img src={`/wallpaper/${encodeURIComponent(name)}`} alt={name.replace(/\.\w+$/, "")} loading="lazy" /> : <span>None</span>}</label>)}
      </fieldset>
    </section>
  );
}
