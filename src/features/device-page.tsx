import { ArrowLeft, Cpu, Link2, RefreshCw, RotateCcw, Unplug } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { explain } from "../backend";
import type { Info, Step } from "../backend/remote";
import type { Page } from "../app/app";
import { useAppState, useStore } from "../app/store";
import type { Device } from "../core/model";
import { Button, Confirm, Empty, Segmented } from "../ui";
import { DeviceArt } from "../ui/device-art";
import { bytes, duration } from "../ui/format";
import { when } from "../ui/time";
import { ConnectDialog, DisconnectDialog, fillHardware } from "./connect";
import { FilesTab } from "./files";
import { KINDS, linkStatus } from "./link-status";
import { TerminalTab } from "./terminal";

const TABS = [{ value: "overview", label: "Overview" }, { value: "files", label: "Files" }, { value: "terminal", label: "Terminal" }, { value: "connection", label: "Connection" }] as const;
export type DeviceTab = (typeof TABS)[number]["value"];

export function DevicePage({ id, tab: first = "overview", path, go }: { id: string; tab?: DeviceTab; path?: string; go: (page: Page, id?: string) => void }) {
  const { data, remote } = useAppState();
  const [tab, setTab] = useState<DeviceTab>(first);
  const [connecting, setConnecting] = useState(false);
  const device = data.devices.find((item) => item.id === id);
  if (!device) return <Empty icon={Unplug} title="This device was removed" action={<Button onClick={() => go("devices")}>All devices</Button>}>Its profile is gone.</Empty>;
  const link = remote.links[id];
  const connected = link?.phase === "connected";
  const [tone, text] = link ? linkStatus(link) : ["none", "Not paired"];
  return (
    <>
      <Button look="quiet" icon={ArrowLeft} className="to-devices" onClick={() => go("devices")}>All devices</Button>
      <header className="device-head">
        <DeviceArt kind={device.kind} />
        <div>
          <h1 tabIndex={-1}>{device.name}</h1>
          <p className="status" data-tone={tone} role="status">{text}</p>
          {link?.via && <p className="hint">Through {link.via.hardware}</p>}
        </div>
        {link && link.phase !== "removed" && <Segmented label="Part" value={tab} options={[...TABS]} onChange={setTab} />}
      </header>
      {!link || link.phase === "removed" ? (
        <Empty icon={Link2} title={link ? "The device no longer knows this computer" : "Not paired yet"} action={<Button look="primary" icon={Link2} onClick={() => setConnecting(true)}>Connect</Button>}>
          Pair once with a code to see how it is doing, move files and open a terminal.
        </Empty>
      ) : (
        <>
          {tab === "overview" && <Overview device={device} connected={connected} />}
          {tab === "files" && <FilesTab deviceId={id} connected={connected} start={path} />}
          {tab === "terminal" && <TerminalTab deviceId={id} name={device.name} connected={connected} />}
          {tab === "connection" && <Connection device={device} connected={connected} />}
        </>
      )}
      {connecting && <ConnectDialog device={device} onClose={() => setConnecting(false)} onDone={() => setConnecting(false)} />}
    </>
  );
}

function Meter({ label, used, total, text }: { label: string; used: number; total: number; text: string }) {
  const part = total ? used / total : 0;
  return (
    <div className="meter">
      <span>{label}</span>
      <meter min={0} max={1} high={0.9} value={part} aria-label={label} aria-valuetext={text}>{text}</meter>
      <span>{text}</span>
    </div>
  );
}

function Overview({ device, connected }: { device: Device; connected: boolean }) {
  const store = useStore();
  const { remote } = useAppState();
  const [info, setInfo] = useState<Info | null>(null);
  const [error, setError] = useState("");
  const [asking, setAsking] = useState<"reboot" | "agent" | null>(null);
  const load = useCallback(async () => {
    try {
      setInfo(await store.ask(device.id, { ask: "info" }, "info"));
      setError("");
    } catch (problem) {
      setError(explain(problem));
    }
  }, [device.id, store]);
  useEffect(() => {
    if (connected) void load();
  }, [connected, load]);
  const stats = remote.links[device.id]?.stats;
  const wrongClock = info && connected && Math.abs(info.clock - Date.now() / 1000) > 600;
  const act = (request: "reboot" | "restart-agent", text: string) =>
    void store.attempt(async () => {
      await store.ask(device.id, { ask: request }, "done");
      store.update((data) => data, { text, deviceId: device.id });
      store.toast(text);
    });
  if (!connected && !info) return <p className="hint">Details appear when the device is connected.</p>;
  return (
    <div className="overview">
      <section>
        <h2>Right now</h2>
        {stats ? (
          <>
            <Meter label="Processor" used={stats.cpu} total={100} text={`${Math.round(stats.cpu)}%`} />
            <Meter label="Memory" used={stats.memoryUsed} total={stats.memoryTotal} text={`${bytes(stats.memoryUsed)} of ${bytes(stats.memoryTotal)}`} />
            <Meter label="Storage" used={stats.diskUsed} total={stats.diskTotal} text={`${bytes(stats.diskUsed)} of ${bytes(stats.diskTotal)}`} />
            <dl>
              {stats.battery !== null && <div><dt>Battery</dt><dd>{stats.battery}%{stats.charging ? ", plugged in" : ""}</dd></div>}
              {stats.temperature !== null && <div><dt>Temperature</dt><dd>{Math.round(stats.temperature)} °C</dd></div>}
              <div><dt>Running for</dt><dd>{duration(stats.uptime)}</dd></div>
              <div><dt>Agent memory</dt><dd>{bytes(stats.agentMemory)}</dd></div>
            </dl>
          </>
        ) : <p className="hint">Waiting for the connection.</p>}
      </section>
      <section>
        <h2>System</h2>
        {error && <p className="field-error" role="alert">{error}</p>}
        {info && (
          <dl>
            <div><dt>Model</dt><dd>{info.model || "Unknown"}</dd></div>
            <div><dt>System</dt><dd>{info.os}</dd></div>
            <div><dt>Processor</dt><dd>{info.cpu}</dd></div>
            <div><dt>Network</dt><dd><ul>{info.ports.map((port) => <li key={port}>{port}</li>)}</ul></dd></div>
            <div><dt>Services</dt><dd><ul>{info.services.map((item) => <li key={item.name} className={item.state === "failed" ? "danger-text" : ""}>{item.name}: {item.state}</li>)}</ul></dd></div>
          </dl>
        )}
        {wrongClock && <p className="notice-line">Its clock is wrong ({new Date(info.clock * 1000).toLocaleString()}). The connection works anyway, but installing updates on it may fail until it has internet or the clock is set.</p>}
      </section>
      <div className="buttons">
        <Button icon={Cpu} disabled={!connected} onClick={() => void store.attempt(async () => {
          const filled = await fillHardware(store, device.id);
          store.toast(filled ? "Added to the Hardware page" : "The Hardware page is already filled in");
        })}>Fill in Hardware page</Button>
        <Button icon={RefreshCw} disabled={!connected} onClick={() => setAsking("agent")}>Restart agent</Button>
        <Button icon={RotateCcw} disabled={!connected} onClick={() => setAsking("reboot")}>Restart device</Button>
      </div>
      {asking === "reboot" && <Confirm title={`Restart ${device.name}?`} action="Restart device" onClose={() => setAsking(null)} onConfirm={() => act("reboot", `Restarted ${device.name}`)}>Everything open on it closes, and unsaved work there is lost. It connects again by itself.</Confirm>}
      {asking === "agent" && <Confirm title="Restart the agent?" action="Restart agent" onClose={() => setAsking(null)} onConfirm={() => act("restart-agent", `Restarted the agent on ${device.name}`)}>Open terminals on {device.name} end. The rest of the device isn't affected.</Confirm>}
    </div>
  );
}

const STEPS: Record<Step["step"], [good: string, bad: string]> = {
  network: ["This computer has a network", "This computer has no cable or Wi-Fi connected"],
  search: ["Searching is allowed on", "Searching is off for the connected network. Turn it on in Settings"],
  agent: ["The agent answers through", "The agent doesn't answer. The device may be off, asleep, or on another network"],
  connection: ["The encrypted connection works", "No connection. A firewall may block it"],
  identity: ["The device proved who it is", "Another device answered at this address"],
  paired: ["Paired with", "The device doesn't know this computer. Connect it again with a code"],
};

function Connection({ device, connected }: { device: Device; connected: boolean }) {
  const store = useStore();
  const { remote } = useAppState();
  const [steps, setSteps] = useState<Step[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [history, setHistory] = useState<string[] | null>(null);
  const [removing, setRemoving] = useState(false);
  const link = remote.links[device.id];
  const check = async () => {
    setBusy(true);
    setSteps((await store.attempt(() => store.backend.remote.diagnose(device.id))) ?? null);
    setBusy(false);
  };
  useEffect(() => {
    if (connected) store.ask(device.id, { ask: "history" }, "history").then((reply) => setHistory(reply.lines), () => {});
  }, [connected, device.id, store]);
  return (
    <div className="overview">
      <section>
        <h2>Connection</h2>
        <dl>
          <div><dt>Through</dt><dd>{link?.via ? `${KINDS[link.via.kind]}, ${link.via.hardware}` : "Not connected"}</dd></div>
          <div><dt>Address</dt><dd>{link?.address ?? "None"}</dd></div>
          <div><dt>Agent version</dt><dd>{link?.version || "Unknown"}</dd></div>
          <div><dt>Device key</dt><dd><code>{link?.key.slice(0, 16)}</code></dd></div>
        </dl>
        <p className="hint">A cable is used before Wi-Fi. If one breaks, the other takes over. The key is how this device is recognized, whatever its address.</p>
        <div className="buttons">
          <Button icon={RefreshCw} disabled={busy} onClick={() => void check()}>{busy ? "Checking" : "Check connection"}</Button>
          <Button icon={Unplug} onClick={() => setRemoving(true)}>Remove pairing</Button>
        </div>
        {steps && (
          <ol className="steps" role="status">
            {steps.map((item) => <li key={item.step} className="status" data-tone={item.ok ? "good" : "bad"}>{STEPS[item.step][item.ok ? 0 : 1]}{item.detail && item.step !== "connection" ? ` ${item.detail}` : ""}</li>)}
          </ol>
        )}
      </section>
      <section>
        <h2>History on the device</h2>
        {history?.length ? (
          <ol className="activity">
            {history.slice(-12).reverse().map((line, i) => {
              const [seconds, ...rest] = line.split(" ");
              return <li key={i}><span>{rest.join(" ")}</span><small>{when(new Date(Number(seconds) * 1000).toISOString())}</small></li>;
            })}
          </ol>
        ) : <p className="hint">What paired computers did there appears here. Times are from the device's own clock.</p>}
      </section>
      {removing && <DisconnectDialog device={device} onClose={() => setRemoving(false)} />}
    </div>
  );
}
