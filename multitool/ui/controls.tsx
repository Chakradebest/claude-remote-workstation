import { useEffect, useState } from "react";
import { Button, Dialog, Field, Segmented } from "../../src/ui";
import { post, type WifiNetwork } from "./api";
import { useAnswer } from "./parts";

interface Control { sound: { volume: number; muted: boolean } | null; brightness: number | null; synchronized: boolean; zone: string }

/** Moves at once, and tells the computer when it has rested for a moment. */
function Slider({ label, value, min = 0, onChange }: { label: string; value: number; min?: number; onChange: (value: number) => void }) {
  const [now, setNow] = useState(value);
  useEffect(() => setNow(value), [value]);
  useEffect(() => {
    if (now === value) return;
    const timer = setTimeout(() => onChange(now), 120);
    return () => clearTimeout(timer);
  }, [now, value, onChange]);
  return <label className="slider"><span>{label}</span><input type="range" min={min} max={100} value={now} onChange={(e) => setNow(Number(e.target.value))} /><output>{now}%</output></label>;
}

const local = (date: Date) => new Date(date.getTime() - date.getTimezoneOffset() * 60000).toISOString().slice(0, 16);

export function ControlSection() {
  const { data, load } = useAnswer<Control>("control");
  const [error, setError] = useState("");
  const [clock, setClock] = useState(false);
  const [time, setTime] = useState(local(new Date()));
  const change = (body: object) => post("control", body).then(() => { setError(""); void load(); }, (problem) => { setError((problem as Error).message); void load(); });
  if (!data) return null;
  return (
    <section>
      <h2>This computer</h2>
      {error && <p className="field-error" role="alert">{error}</p>}
      {data.sound ? (
        <>
          <Slider label="Volume" value={data.sound.volume} onChange={(value) => void change({ set: "volume", value })} />
          <label className="check"><input type="checkbox" checked={data.sound.muted} onChange={() => void change({ set: "mute", value: !data.sound!.muted })} /><span>Sound off</span></label>
        </>
      ) : <p className="hint">No sound output was found.</p>}
      {data.brightness !== null && <Slider label="Brightness" min={5} value={data.brightness} onChange={(value) => void change({ set: "brightness", value })} />}
      <div className="setting">
        <div><span>Date and time</span><p className="hint">{new Date().toLocaleString()}{data.zone && `, ${data.zone}`}. {data.synchronized ? "Set by the internet." : "Not checked with the internet. It sets itself once this computer is online."}</p></div>
        {!data.synchronized && <Button onClick={() => { setTime(local(new Date())); setClock(true); }}>Set</Button>}
      </div>
      {clock && (
        <Dialog title="Set date and time" onClose={() => setClock(false)} onSubmit={() => { void change({ set: "clock", value: time.replace("T", " ") }); setClock(false); }}
          footer={<><Button onClick={() => setClock(false)}>Cancel</Button><Button look="primary" type="submit">Set</Button></>}>
          <Field label="Date and time" hint="The system asks for your password, up to three times.">{(props) => <input {...props} type="datetime-local" value={time} onChange={(e) => setTime(e.target.value)} />}</Field>
        </Dialog>
      )}
    </section>
  );
}

export function JoinDialog({ network, bands, onClose, onDone }: { network: WifiNetwork; bands: string[]; onClose: () => void; onDone: () => void }) {
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [band, setBand] = useState("");
  const open = !network.security;
  const submit = async () => {
    setBusy(true);
    setError("");
    try {
      await post("wifi/join", { name: network.name, security: network.security, password, band });
      onDone();
      onClose();
    } catch (problem) {
      setError((problem as Error).message);
      setBusy(false);
    }
  };
  return (
    <Dialog title={network.connected ? `Change ${network.name}` : `Join ${network.name}`} onClose={onClose} onSubmit={() => void submit()} footer={<><Button onClick={onClose}>Cancel</Button><Button look="primary" type="submit" disabled={busy}>{busy ? "Connecting" : network.connected ? "Connect again" : "Join"}</Button></>}>
      {open ? <><p>This network has no password. Others nearby can read what isn't encrypted.</p>{error && <p className="field-error" role="alert">{error}</p>}</>
        : <Field label="Password" error={error} hint="Leave it empty if this computer already knows the network.">{(props) => <input {...props} type="password" autoFocus autoComplete="off" maxLength={63} value={password} onChange={(e) => setPassword(e.target.value)} />}</Field>}
      <div className="field">
        <span className="label">Band</span>
        <Segmented label="Band" value={band} onChange={setBand} options={[{ value: "", label: "Automatic" }, ...["2.4", "5"].filter((item) => bands.includes(item)).map((item) => ({ value: item, label: `${item} GHz` }))]} />
        <p className="hint">{bands.length > 1 ? "This network offers both. 5 GHz is faster nearby, 2.4 GHz reaches further." : `This network was only seen at ${bands[0]} GHz here.`}</p>
      </div>
    </Dialog>
  );
}
