import { ClipboardCheck, FileText, Plus, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { THEMES, colorsOf } from "../../src/app/themes";
import type { Settings } from "../../src/core/model";
import { Button, Confirm, Dialog, Empty, Field, IconButton, PageHeader, Segmented, useErrors } from "../../src/ui";
import { bytes, duration } from "../../src/ui/format";
import { Problem, get, post, type Assessment, type Device, type Finding, type Hardware, type Health, type Network, type Notice, type Overview, type RecordInfo, type WifiNetwork } from "./api";
import { CopySection, WallpaperSection } from "./market";
import { ControlSection, JoinDialog } from "./controls";
import type { Go } from "./main";
import { At, Findings, History, NAMES, Notices, Runner, SaveReport, Scoped, useAnswer, useCheck, usable, useWork } from "./parts";

function Graph({ values, label }: { values: number[]; label: string }) {
  const points = values.map((value, i) => `${(i / 59) * 300},${58 - value * 0.56}`);
  const from = ((60 - values.length) / 59) * 300;
  return (
    <svg className="graph" viewBox="0 0 300 60" preserveAspectRatio="none" role="img" aria-label={label}>
      <path className="grid" d="M0 2H300M0 30H300M0 58H300" />
      {values.length > 1 && <g transform={`translate(${from} 0)`}><polygon points={`0,58 ${points.join(" ")} ${((values.length - 1) / 59) * 300},58`} /><polyline points={points.join(" ")} /></g>}
    </svg>
  );
}
function Gauge({ label, used, total, text }: { label: string; used: number; total: number; text?: string }) {
  const shown = text ?? `${bytes(used)} of ${bytes(total)}`;
  return <div className="meter"><span>{label}</span><meter min={0} max={1} high={0.9} value={total ? used / total : 0} aria-label={label} aria-valuetext={shown}>{shown}</meter><span>{shown}</span></div>;
}

export function DashboardPage({ go }: { go: Go }) {
  const overview = useAnswer<Overview>("overview");
  const network = useAnswer<Network>("network");
  const hardware = useAnswer<Hardware>("hardware");
  const records = useAnswer<RecordInfo[]>("records");
  const [health, setHealth] = useState<Health | null>(null);
  const [cpu, setCpu] = useState<number[]>([]);
  const last = useRef<[number, number] | null>(null);
  useEffect(() => {
    const ask = () => void get<Health>("health").then((next) => {
      const before = last.current;
      last.current = next.cpu;
      setHealth(next);
      if (before && next.cpu[1] > before[1]) setCpu((all) => [...all, ((next.cpu[0] - before[0]) / (next.cpu[1] - before[1])) * 100].slice(-60));
    }, () => {});
    ask();
    const timer = setInterval(ask, 2000);
    return () => clearInterval(timer);
  }, []);
  const system = overview.data?.system;
  const broken = hardware.data?.devices.filter((device) => device.state === "no-driver" || device.state === "driver-idle") ?? [];
  const now = cpu.at(-1);
  return (
    <>
      <PageHeader title={system?.model || system?.host || "This computer"} />
      {overview.error && <p className="field-error" role="alert">{overview.error}</p>}
      <div className="overview">
        <section>
          <h2>Right now</h2>
          <div className="cpu"><div><span>Processor</span><strong>{now === undefined ? "" : `${Math.round(now)}%`}</strong></div><Graph values={cpu} label="Processor use over the last two minutes" /></div>
          {health && (
            <>
              <Gauge label="Memory" used={health.memory[0]} total={health.memory[1]} />
              {health.swap[1] > 0 && <Gauge label="Swap" used={health.swap[0]} total={health.swap[1]} />}
              <Gauge label="Storage" used={health.disk[0]} total={health.disk[1]} />
              <dl>
                {health.battery && <div><dt>Battery</dt><dd>{health.battery.percent}%, {health.battery.status.toLowerCase()}{health.battery.wear !== null && `. Holds ${health.battery.wear}% of what it did when new`}</dd></div>}
                {health.temperatures.length > 0 && <div><dt>Temperature</dt><dd><ul>{health.temperatures.map(([name, value]) => <li key={name}>{Math.round(value)} °C {name}</li>)}</ul></dd></div>}
                <div><dt>Running for</dt><dd>{duration(health.uptime)}</dd></div>
              </dl>
            </>
          )}
        </section>
        <section>
          <h2>Needs attention</h2>
          <ul className="attention">
            {health?.failed.map((name) => <li key={name} className="status" data-tone="bad">The service {name} has failed</li>)}
            {broken.map((device) => <li key={device.bus + device.id + device.detail}><button type="button" onClick={() => go("hardware")} className="status" data-tone="part">{device.name}: {device.state === "no-driver" ? "no driver" : "driver not running"}</button></li>)}
            {health && health.disk[1] > 0 && health.disk[0] / health.disk[1] > 0.9 && <li className="status" data-tone="bad">Storage is almost full</li>}
            {health && hardware.data && !health.failed.length && !broken.length && health.disk[0] / health.disk[1] <= 0.9 && <li className="status" data-tone="good">Nothing found</li>}
          </ul>
          <h2 className="next">Connections</h2>
          <ul className="attention">{network.data?.interfaces.map((port) => <li key={port.name}><button type="button" onClick={() => go("network")} className="status" data-tone={port.up ? "good" : "none"}>{port.kind}: {port.up ? `connected${port.speed ? `, ${port.speed} Mbit/s` : ""}` : "not connected"}</button></li>)}</ul>
          <h2 className="next">Last results</h2>
          {records.data?.length ? <ol className="activity">{records.data.slice(0, 5).map((item) => <li key={item.id}><span>{NAMES[item.kind]}{item.target && `: ${item.target}`}</span><At at={item.at} /></li>)}</ol> : <p className="hint">Results of your checks appear here.</p>}
        </section>
      </div>
    </>
  );
}

const STATES: Record<Device["state"], [tone: string, text: string]> = {
  working: ["good", "Working"], "driver-idle": ["part", "Driver available, not running"], "no-driver": ["bad", "No driver on this system"], passive: ["none", "Needs no driver"],
};
export function HardwarePage() {
  const { data, error, load } = useAnswer<Hardware>("hardware");
  const { data: overview } = useAnswer<Overview>("overview");
  const [all, setAll] = useState(false);
  useEffect(() => {
    const timer = setInterval(() => void load(), 3000);
    return () => clearInterval(timer);
  }, [load]);
  const devices = data?.devices.filter((device) => all || !["Internal", "USB hub"].includes(device.kind)) ?? [];
  const system = overview?.system;
  const marks = { yes: ["good", "Yes"], no: ["none", "No"], unknown: ["part", "Unknown"] } as const;
  return (
    <>
      <PageHeader title="Hardware"><Segmented label="Show" value={all ? "all" : "main"} onChange={(value) => setAll(value === "all")} options={[{ value: "main", label: "Main devices" }, { value: "all", label: "Everything" }]} /></PageHeader>
      {error && <p className="field-error" role="alert">{error}</p>}
      <p className="hint">Plug something in and it appears here within a few seconds.</p>
      <table className="grid-table">
        <thead><tr><th>Device</th><th>Type</th><th>Driver</th><th>State</th></tr></thead>
        <tbody>
          {devices.map((device) => {
            const [tone, text] = STATES[device.state];
            return <tr key={device.bus + device.id + device.detail}><td>{device.name}<small>{device.bus} {device.id}, {device.detail}</small></td><td>{device.kind}</td><td><code>{device.driver || "none"}</code></td><td><span className="status" data-tone={tone}>{text}</span></td></tr>;
          })}
        </tbody>
      </table>
      <div className="overview below">
        <section>
          <h2>What this computer can do</h2>
          <dl>{data?.abilities.map((item) => <div key={item.name}><dt>{item.name}</dt><dd><span className="status" data-tone={marks[item.state][0]}>{marks[item.state][1]}</span><small>{item.detail}</small></dd></div>)}</dl>
        </section>
        {system && <section>
          <h2>System</h2>
          <dl>{([["Model", system.model], ["System", system.os], ["Kernel", `${system.kernel}, ${system.architecture}`], ["Processor", `${system.cpu}, ${system.cores} cores`], ["Memory", bytes(system.memory)], ["Disks", system.disk], ["Firmware", system.firmware]] as const).map(([name, value]) => <div key={name}><dt>{name}</dt><dd>{value || "Unknown"}</dd></div>)}</dl>
        </section>}
      </div>
    </>
  );
}

/** Each network as a hill over the channels it uses, as high as its signal. */
function Channels({ networks }: { networks: WifiNetwork[] }) {
  const near = networks.filter((network) => network.frequency < 3000);
  if (!near.length) return null;
  const x = (channel: number) => 20 + channel * 37;
  return (
    <figure>
      <svg className="channels" viewBox="0 0 580 170" role="img" aria-label="Networks on the 2.4 GHz channels">
        <path className="grid" d="M20 10H560M20 75H560M20 140H560" />
        {near.toReversed().map((network) => <path key={network.address} className={network.connected ? "own" : ""} d={`M${x(network.channel - 2)} 140 Q${x(network.channel)} ${140 - network.signal * 2.6} ${x(network.channel + 2)} 140`} />)}
        {Array.from({ length: 13 }, (_, i) => <text key={i} x={x(i + 1)} y="160">{i + 1}</text>)}
      </svg>
      <figcaption className="hint">2.4 GHz channels. Networks that overlap slow each other down. The filled one is yours.</figcaption>
    </figure>
  );
}
const RATINGS: Record<WifiNetwork["rating"], [string, string]> = { open: ["bad", "No password"], broken: ["bad", "Unsafe"], weak: ["part", "Outdated"], good: ["good", "Good"], strong: ["good", "Strong"] };

const bandOf = (network: WifiNetwork) => (network.frequency > 5900 ? "6" : network.frequency > 3000 ? "5" : "2.4");

export function WifiPage() {
  const { record, records, pick, id } = useCheck<{ networks: WifiNetwork[]; advice: Notice[] }>("wifi");
  const { start } = useWork();
  const [joining, setJoining] = useState<WifiNetwork | null>(null);
  const [joined, setJoined] = useState("");
  const [shown, setShown] = useState("all");
  const seen = [...new Set((record?.data.networks ?? []).map(bandOf))].sort();
  const list = (record?.data.networks ?? []).filter((network) => shown === "all" || bandOf(network) === shown);
  return (
    <>
      <PageHeader title="Wi-Fi" />
      <p>Lists networks nearby and what they announce about themselves. It only listens, unless you join one.</p>
      {joined && <p className="status" data-tone="good" role="status">Connected to {joined}</p>}
      <Runner kind="wifi" label="Look for networks" />
      <History records={records} id={id} pick={pick} />
      {record && (
        <>
          <Notices items={record.data.advice} />
          {shown !== "5" && <Channels networks={record.data.networks} />}
          {seen.length > 1 && <Segmented label="Band" value={shown} onChange={setShown} options={[{ value: "all", label: "Both bands" }, ...seen.map((item) => ({ value: item, label: `${item} GHz (${record.data.networks.filter((network) => bandOf(network) === item).length})` }))]} />}
          <table className="grid-table">
            <thead><tr><th>Network</th><th>Signal</th><th>Channel</th><th>Protection</th><th><span className="hidden">Actions</span></th></tr></thead>
            <tbody>{list.map((network) => (
              <tr key={network.address + network.channel}>
                <td>{network.name || "Hidden name"}{network.connected && " (connected)"}<small>{network.address}, {network.rate}</small></td>
                <td><meter min={0} max={100} value={network.signal} aria-label={`Signal ${network.signal}%`} /><small>{network.signal}%</small></td>
                <td>{network.channel}<small>{bandOf(network)} GHz</small></td>
                <td><span className="status" data-tone={RATINGS[network.rating][0]}>{RATINGS[network.rating][1]}</span><small>{network.security || "None"}</small></td>
                <td className="row-actions">{network.name && <Button aria-label={`${network.connected ? "Change" : "Join"} ${network.name}`} onClick={() => setJoining(network)}>{network.connected ? "Change band" : "Join"}</Button>}</td>
              </tr>
            ))}</tbody>
          </table>
        </>
      )}
      {joining && <JoinDialog network={joining} bands={[...new Set(record!.data.networks.filter((network) => network.name === joining.name).map(bandOf))].sort()} onClose={() => setJoining(null)} onDone={() => { setJoined(joining.name); void start("wifi").catch(() => {}); }} />}
    </>
  );
}

interface Found { address: string; name: string; kind: string; signal: number | null; paired: boolean; connected: boolean; services: string[] }
export function BluetoothPage() {
  const adapter = useAnswer<{ present: string | null; tool: boolean; service: boolean; powered: boolean; discoverable: boolean; services: string[] }>("bluetooth").data;
  const { record, records, pick, id } = useCheck<{ devices: Found[] }>("bluetooth");
  return (
    <>
      <PageHeader title="Bluetooth" />
      <p>Lists devices that show themselves. It doesn't pair, connect or disturb anything.</p>
      {adapter && <p className="status" data-tone={adapter.present && adapter.powered ? "good" : "bad"}>{!adapter.present ? "No adapter is running" : !adapter.service ? "The Bluetooth service isn't running" : adapter.powered ? `Adapter ${adapter.present} is ready${adapter.discoverable ? ", and others can see this computer" : ""}` : "Bluetooth is turned off"}</p>}
      <Runner kind="bluetooth" label="Look for devices" />
      <History records={records} id={id} pick={pick} />
      {record && (record.data.devices.length ? (
        <table className="grid-table">
          <thead><tr><th>Device</th><th>Type</th><th>Signal</th><th>State</th></tr></thead>
          <tbody>{record.data.devices.map((device) => (
            <tr key={device.address}><td>{device.name || "No name"}<small>{device.address}{device.services.length > 0 && `, ${device.services.slice(0, 4).join(", ")}`}</small></td><td>{device.kind || "Unknown"}</td><td>{device.signal === null ? "Unknown" : `${device.signal} dBm`}</td><td>{device.connected ? "Connected" : device.paired ? "Paired" : "Nearby"}</td></tr>
          ))}</tbody>
        </table>
      ) : <p>No devices showed themselves. Many do so only while you search for them or press their pairing button.</p>)}
    </>
  );
}

export function NetworkPage() {
  const { data, error } = useAnswer<Network>("network");
  const { record, records, pick, id } = useCheck<{ steps: { name: string; state: string; detail: string; advice: string }[] }>("network");
  const tones: Record<string, string> = { good: "good", warn: "part", bad: "bad", none: "none" };
  const [said, setSaid] = useState("");
  const names = (open: boolean) => post("names", { public: open }).then(() => setSaid(open ? "Public name servers are in use. Check the connection again." : "This network's own name servers are in use."), (problem) => setSaid((problem as Error).message));
  return (
    <>
      <PageHeader title="Network" />
      {error && <p className="field-error" role="alert">{error}</p>}
      <table className="grid-table">
        <thead><tr><th>Interface</th><th>State</th><th>Addresses</th><th>Traffic</th></tr></thead>
        <tbody>{data?.interfaces.map((port) => (
          <tr key={port.name}><td>{port.kind}<small>{port.name}, driver {port.driver}, {port.mac}</small></td><td><span className="status" data-tone={port.up ? "good" : "none"}>{port.up ? "Connected" : "Not connected"}</span>{port.speed && port.up && <small>{port.speed} Mbit/s, {port.duplex} duplex</small>}</td>
            <td>{port.addresses.length ? port.addresses.map((address) => <code key={address}>{address}</code>) : "None"}</td><td>{bytes(port.received)} in<small>{bytes(port.sent)} out, {port.errors} errors</small></td></tr>
        ))}</tbody>
      </table>
      {data && <p className="hint">Router: {data.gateways.map(([address, port]) => `${address} on ${port}`).join(", ") || "none"}. Name servers: {data.nameServers.join(", ") || "none"}.</p>}
      {data?.repair && data.repair.did.length > 0 && <p className="status" data-tone="good">Repaired by itself: {data.repair.did.join("; ")}.</p>}
      <h2 className="next">Connection check</h2>
      <p>Goes from the plug outward: cable, address, router, names, internet. It sends 20 pings to your own router and asks for three well-known names.</p>
      <Runner kind="network" label="Check connection" />
      <History records={records} id={id} pick={pick} />
      {record?.data.steps.some((step) => step.name.startsWith("Names") && step.state !== "good") && (
        <div className="needs"><div><strong>Websites don't open because names can't be looked up</strong><p>This often happens on phone and PC hotspots. This network can use public name servers instead, from Cloudflare and Quad9. They then see which sites are looked up here.</p><Button look="primary" onClick={() => void names(true)}>Use public name servers</Button></div></div>
      )}
      <p className="hint" role="status">{said} <Button look="quiet" onClick={() => void names(false)}>Use this network's own name servers</Button></p>
      {record && <ol className="check-steps">{record.data.steps.map((step) => <li key={step.name}><p className="status" data-tone={tones[step.state]}><strong>{step.name}</strong></p><p>{step.detail}</p>{step.advice && <p className="hint">{step.advice}</p>}</li>)}</ol>}
    </>
  );
}

export function InventoryPage({ go }: { go: Go }) {
  const { record, records, pick, id } = useCheck<{ devices: { address: string; mac: string | null; services: { port: number; name: string }[] }[]; findings: Finding[]; asked: number; ports: number[] }>("inventory");
  return (
    <>
      <PageHeader title="Discovery" />
      <p>Finds devices in an approved local network, and which of 16 common services they offer. It opens ordinary connections at the agreed pace, sends nothing and tries no logins.</p>
      <Scoped kind="inventory" label="Take inventory" fits={(target) => /^[\d./]+$/.test(target)} go={go} />
      <History records={records} id={id} pick={pick} />
      {record && (
        <>
          <h2 className="next">Findings</h2>
          <Findings items={record.data.findings} />
          <h2 className="next">{record.data.devices.length} devices among {record.data.asked} addresses</h2>
          <table className="grid-table"><thead><tr><th>Address</th><th>Services</th></tr></thead><tbody>{record.data.devices.map((device) => <tr key={device.address}><td>{device.address}<small>{device.mac ?? ""}</small></td><td>{device.services.map((service) => `${service.name} (${service.port})`).join(", ") || "None of the 16"}</td></tr>)}</tbody></table>
        </>
      )}
    </>
  );
}

export function WebsitePage({ go }: { go: Go }) {
  const { record, records, pick, id } = useCheck<{ host: string; addresses: string[]; redirect: string | null; status?: number; certificate?: Record<"subject" | "issuer" | "from" | "until" | "check" | "version" | "cipher", string>; findings: Finding[] }>("website");
  const certificate = record?.data.certificate;
  return (
    <>
      <PageHeader title="Website" />
      <p>Opens one page the way a browser does, and looks at its certificate, encryption and headers. It needs internet.</p>
      <Scoped kind="website" label="Check website" fits={(target) => !/^[\d./]+$/.test(target)} go={go} />
      <History records={records} id={id} pick={pick} />
      {record && (
        <>
          <h2 className="next">Findings for {record.data.host}</h2>
          <Findings items={record.data.findings} />
          {certificate && <><h2 className="next">Certificate and encryption</h2><dl className="wide">{([["Issued by", certificate.issuer], ["For", certificate.subject], ["Valid", `${certificate.from} to ${certificate.until}`], ["Trusted", certificate.check], ["Encryption", `${certificate.version}, ${certificate.cipher}`], ["Without HTTPS", record.data.redirect ? `leads to ${record.data.redirect}` : "no redirect"], ["Addresses", record.data.addresses.join(", ")]] as const).map(([name, value]) => <div key={name}><dt>{name}</dt><dd>{value}</dd></div>)}</dl></>}
        </>
      )}
    </>
  );
}

export function AssessmentsPage() {
  const [round, setRound] = useState(0);
  const { data, error } = useAnswer<Assessment[]>("assessments", round);
  const records = useAnswer<RecordInfo[]>("records", round);
  const [adding, setAdding] = useState(false);
  const [closing, setClosing] = useState<Assessment | null>(null);
  const again = () => setRound((n) => n + 1);
  return (
    <>
      <PageHeader title="Assessments"><Button look="primary" icon={Plus} onClick={() => setAdding(true)}>New assessment</Button></PageHeader>
      <p>An assessment says what you may check, who allowed it, and when. Checks that contact other systems can't go beyond it. It can't be changed later, only closed.</p>
      {error && <p className="field-error" role="alert">{error}</p>}
      {data && !data.length && <Empty icon={ClipboardCheck} title="No assessments yet" action={<Button icon={Plus} onClick={() => setAdding(true)}>Make the first one</Button>}>For your own home network, it takes a minute.</Empty>}
      <ul className="cards">
        {data?.map((item) => {
          const count = records.data?.filter((record) => record.assessment === item.id).length ?? 0;
          const now = Date.now() / 1000;
          const [tone, text] = item.closed ? ["none", "Closed"] : now < item.starts ? ["none", "Not started"] : now > item.ends ? ["none", "Ended"] : ["good", "Active"];
          return (
            <li key={item.id} className="detail">
              <div className="detail-title"><h2>{item.name}</h2><p className="status" data-tone={tone}>{text}</p></div>
              <dl className="wide">{([["Owner", item.owner], ["Authorization", item.authorization], ["Targets", item.targets.join(", ")], ["Checks", item.methods.map((method) => (method === "website" ? "Website" : "Discovery")).join(", ")], ["Time", `${new Date(item.starts * 1000).toLocaleString()} to ${new Date(item.ends * 1000).toLocaleString()}`], ["Limit", `${item.rate} connections per second`], ["Emergency contact", item.contact], ["Stop when", item.stopConditions]] as const).map(([name, value]) => <div key={name}><dt>{name}</dt><dd>{value}</dd></div>)}</dl>
              <div className="buttons">{count > 0 && <SaveReport assessment={item.id} label={`Save report with ${count} ${count === 1 ? "result" : "results"}`} />}{!item.closed && <Button onClick={() => setClosing(item)}>Close assessment</Button>}</div>
            </li>
          );
        })}
      </ul>
      {adding && <AssessmentForm onClose={() => setAdding(false)} onSaved={again} />}
      {closing && <Confirm title={`Close ${closing.name}?`} action="Close assessment" onClose={() => setClosing(null)} onConfirm={() => void post(`assessments/${closing.id}/close`).then(again)}>No more checks can use it. Its results and reports stay.</Confirm>}
    </>
  );
}

const local = (date: Date) => new Date(date.getTime() - date.getTimezoneOffset() * 60000).toISOString().slice(0, 16);
function AssessmentForm({ onClose, onSaved }: { onClose: () => void; onSaved: () => void }) {
  const [draft, setDraft] = useState({ name: "", owner: "", authorization: "", targets: "", inventory: true, website: false, starts: local(new Date()), ends: local(new Date(Date.now() + 86400000)), rate: "10", contact: "", stopConditions: "", confirmed: false });
  const [errors, setErrors] = useErrors();
  const [error, setError] = useState("");
  const set = (change: Partial<typeof draft>) => setDraft({ ...draft, ...change });
  const seconds = (text: string) => Math.floor(new Date(text).getTime() / 1000) || 0;
  const submit = async () => {
    try {
      await post("assessments", { ...draft, targets: draft.targets.split(/[\n,]/), methods: [draft.inventory && "inventory", draft.website && "website"].filter(Boolean), starts: seconds(draft.starts), ends: seconds(draft.ends), rate: Math.max(0, Number.parseInt(draft.rate) || 0) });
      onSaved();
      onClose();
    } catch (problem) {
      const { message, fields } = problem as Problem;
      setErrors(fields ?? {});
      setError(fields && Object.keys(fields).length ? "" : message);
    }
  };
  const line = (field: "name" | "owner" | "authorization" | "contact" | "stopConditions", label: string, hint?: string) => <Field label={label} error={errors[field]} hint={hint}>{(props) => <input {...props} value={draft[field]} onChange={(e) => set({ [field]: e.target.value })} />}</Field>;
  return (
    <Dialog title="New assessment" onClose={onClose} onSubmit={() => void submit()} footer={<><Button onClick={onClose}>Cancel</Button><Button look="primary" type="submit">Save assessment</Button></>}>
      {error && <p className="field-error" role="alert">{error}</p>}
      {line("name", "Name", "Such as Home network, December.")}
      {line("owner", "Owner of the systems")}
      {line("authorization", "Authorization", "Who allowed it, when, and where that is written down. For your own systems, say so.")}
      <Field label="Targets" error={errors.targets} hint="One per line: 192.168.1.0/24, 192.168.1.20 or example.com. A name doesn't include its subdomains.">{(props) => <textarea {...props} className="code" rows={3} spellCheck={false} value={draft.targets} onChange={(e) => set({ targets: e.target.value })} />}</Field>
      <fieldset className="field"><legend className="label">Allowed checks</legend>
        <label className="check"><input type="checkbox" checked={draft.inventory} onChange={() => set({ inventory: !draft.inventory })} /><span>Discovery in a local network</span></label>
        <label className="check"><input type="checkbox" checked={draft.website} onChange={() => set({ website: !draft.website })} /><span>Website check</span></label>
        {errors.methods && <p className="field-error">{errors.methods}</p>}
      </fieldset>
      <div className="pair">
        <Field label="From" error={errors.starts}>{(props) => <input {...props} type="datetime-local" value={draft.starts} onChange={(e) => set({ starts: e.target.value })} />}</Field>
        <Field label="Until" error={errors.ends}>{(props) => <input {...props} type="datetime-local" value={draft.ends} onChange={(e) => set({ ends: e.target.value })} />}</Field>
      </div>
      <Field label="New connections per second" error={errors.rate} hint="1 to 20. 10 is gentle for a home network.">{(props) => <input {...props} inputMode="numeric" value={draft.rate} onChange={(e) => set({ rate: e.target.value })} />}</Field>
      {line("contact", "Emergency contact", "Who to call if something goes wrong.")}
      {line("stopConditions", "Stop when", "Such as a service becoming slow or the owner asking for it.")}
      <div className="field"><label className="check"><input type="checkbox" checked={draft.confirmed} aria-invalid={Boolean(errors.confirmed)} onChange={() => set({ confirmed: !draft.confirmed })} /><span>I own these systems, or have the owner's written permission for these checks.</span></label>{errors.confirmed && <p className="field-error">{errors.confirmed}</p>}</div>
    </Dialog>
  );
}

export function ReportsPage() {
  const [round, setRound] = useState(0);
  const { data, error } = useAnswer<RecordInfo[]>("records", round);
  const assessments = useAnswer<Assessment[]>("assessments");
  const log = useAnswer<string[]>("log", round);
  const [removing, setRemoving] = useState<RecordInfo | null>(null);
  return (
    <>
      <PageHeader title="Evidence and reports" />
      <p>Every result is kept on this computer with a checksum. Reports go to the folder “Multitool reports” in your home folder, where your main PC can fetch them.</p>
      {error && <p className="field-error" role="alert">{error}</p>}
      {data && !data.length && <Empty icon={FileText} title="No results yet">Run a check, and its result is kept here.</Empty>}
      {data && data.length > 0 && (
        <table className="grid-table">
          <thead><tr><th>Result</th><th>Assessment</th><th>Checksum</th><th><span className="hidden">Actions</span></th></tr></thead>
          <tbody>{data.map((item) => (
            <tr key={item.id}><td>{NAMES[item.kind]}{item.target && `: ${item.target}`}<small><At at={item.at} />{item.findings !== null && `, ${item.findings} findings`}</small></td><td>{assessments.data?.find((other) => other.id === item.assessment)?.name ?? "None"}</td><td><span className="status" data-tone={item.intact ? "good" : "bad"}>{item.intact ? "Matches" : "Changed"}</span></td>
              <td className="row-actions"><SaveReport record={item.id} /><IconButton icon={Trash2} label="Delete result" onClick={() => setRemoving(item)} /></td></tr>
          ))}</tbody>
        </table>
      )}
      <h2 className="next">Log</h2>
      <ol className="activity log">{log.data?.slice(0, 40).map((line, i) => { const [at, ...rest] = line.split(" "); return <li key={i}><span>{rest.join(" ")}</span><At at={Number(at)} /></li>; })}</ol>
      {removing && <Confirm title="Delete this result?" action="Delete result" onClose={() => setRemoving(null)} onConfirm={() => void post(`records/${removing.id}/delete`).then(() => setRound((n) => n + 1))}>It can't be brought back. Reports you saved stay.</Confirm>}
    </>
  );
}

export function SettingsPage({ settings, set }: { settings: Settings; set: (change: Partial<Settings>) => void }) {
  const { data } = useAnswer<Overview>("overview");
  const dark = document.documentElement.dataset.theme === "dark";
  return (
    <>
      <PageHeader title="Settings" />
      <div className="settings">
        <section>
          <h2>Appearance</h2>
          <div className="setting"><span>Mode</span><Segmented label="Mode" value={settings.mode} onChange={(mode) => set({ mode })} options={[{ value: "system", label: "System" }, { value: "light", label: "Light" }, { value: "dark", label: "Dark" }]} /></div>
          <div className="setting"><span>Theme</span><fieldset className="swatches"><legend className="hidden">Theme</legend>{Object.entries(THEMES).map(([id, theme]) => { const colors = colorsOf(id, dark); return <label key={id}><input type="radio" name="theme" checked={settings.theme === id} onChange={() => set({ theme: id })} /><span className="swatch" style={{ background: colors.canvas }}><i style={{ background: colors.surface }} /><i style={{ background: colors.primary }} /></span>{theme.name}</label>; })}</fieldset></div>
        </section>
        {data?.desktop && <WallpaperSection />}
        <ControlSection />
        {data?.desktop && <CopySection />}
        <section>
          <h2>Tools it uses</h2>
          <p>HackOS uses programs that come with Lubuntu. Without one, that part doesn't work.</p>
          <ul>{data && ([["wifi", "Wi-Fi", "nmcli"], ["bluetooth", "Bluetooth", "bluetoothctl"], ["network", "Network", "ip and ping"], ["website", "Website", "openssl"]] as const).map(([key, name, program]) => <li key={key} className="status" data-tone={data.tools[key] ? "good" : "bad"}>{name}: {program} {data.tools[key] ? "found" : "missing"}</li>)}</ul>
        </section>
        <section><h2>About</h2><p>HackOS, version {data?.version}. It answers only this computer's own browser, needs no internet except for website checks, and closes itself five minutes after its window. As the desktop, it stays open.</p></section>
      </div>
    </>
  );
}
export { usable };
