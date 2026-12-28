import { Play, Square, TriangleAlert } from "lucide-react";
import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { Button, Field, When } from "../../src/ui";
import { get, post, type Assessment, type Finding, type Job, type Kind, type Notice, type RecordInfo } from "./api";

export const iso = (seconds: number) => new Date(seconds * 1000).toISOString();
export const NAMES: Record<Kind, string> = { wifi: "Wi-Fi survey", bluetooth: "Bluetooth inventory", network: "Connection check", inventory: "Network inventory", website: "Website check" };

/** A picture from the folder for own pictures, or what comes with the system. */
export function Own({ name, className, children }: { name: string; className?: string; children?: ReactNode }) {
  const [missing, setMissing] = useState(false);
  return missing ? <>{children}</> : <img className={className} src={`/own/${name}`} alt="" onError={() => setMissing(true)} />;
}

/** Answers from before. A page opens with them at once, and refreshes behind them. */
const known = new Map<string, unknown>();
export function prepare(...paths: string[]) {
  for (const path of paths) void get(path).then((data) => known.set(path, data), () => {});
}

/** Asks once, and again when `again` changes. */
export function useAnswer<T>(path: string | null, again?: unknown) {
  const [data, setData] = useState<T | null>(() => (path && (known.get(path) as T)) || null);
  const [error, setError] = useState("");
  const load = useCallback(async () => {
    if (!path) return;
    if (known.has(path)) setData(known.get(path) as T);
    try {
      const next = await get<T>(path);
      // The same answer again changes nothing on the screen, so nothing is drawn again.
      const same = known.has(path) && JSON.stringify(known.get(path)) === JSON.stringify(next);
      if (!same) {
        known.set(path, next);
        setData(next);
      }
      setError("");
    } catch (problem) {
      setError((problem as Error).message);
    }
  }, [path]);
  useEffect(() => void load(), [load, again]);
  return { data, error, load };
}

interface Work {
  job: Job | null;
  start: (kind: Kind, target?: string, assessment?: string) => Promise<void>;
  stop: () => void;
}
const WorkContext = createContext<Work | null>(null);
export const useWork = () => useContext(WorkContext)!;

export function WorkProvider({ children }: { children: ReactNode }) {
  const [job, setJob] = useState<Job | null>(null);
  const running = job?.state === "running";
  useEffect(() => void get<Job | null>("job").then(setJob, () => {}), []);
  useEffect(() => {
    if (!running) return;
    const timer = setInterval(() => void get<Job | null>("job").then(setJob, () => {}), 500);
    return () => clearInterval(timer);
  }, [running]);
  const start = async (kind: Kind, target = "", assessment?: string) => setJob(await post<Job>("job", { kind, target, assessment }));
  return <WorkContext value={{ job, start, stop: () => void post("job/stop") }}>{children}</WorkContext>;
}

/** The start button, progress and last result of one kind of check. */
export function useCheck<T>(kind: Kind) {
  const { job } = useWork();
  const [picked, setPicked] = useState<string | null>(null);
  const own = job?.kind === kind ? job : null;
  const list = useAnswer<RecordInfo[]>("records", own?.record);
  const latest = own?.record ?? list.data?.find((item) => item.kind === kind)?.id ?? null;
  useEffect(() => setPicked(null), [own?.record]);
  const id = picked ?? latest;
  const record = useAnswer<{ id: string; at: number; target: string; data: T }>(id && `records/${id}`);
  return { record: record.data?.id === id ? record.data : null, records: list.data?.filter((item) => item.kind === kind) ?? [], pick: setPicked, id };
}

export function Runner({ kind, label, target, assessment, disabled }: { kind: Kind; label: string; target?: string; assessment?: string; disabled?: boolean }) {
  const { job, start, stop } = useWork();
  const [error, setError] = useState("");
  const running = job?.state === "running";
  const own = job?.kind === kind;
  const begin = () => start(kind, target, assessment).then(() => setError(""), (problem) => setError((problem as Error).message));
  const failed = error || (own && job.state === "failed" ? job.text : "");
  return (
    <div className="runner">
      {running && own
        ? <Button icon={Square} onClick={stop}>Stop</Button>
        : <Button look="primary" icon={Play} disabled={disabled || running} onClick={() => void begin()}>{label}</Button>}
      {running && own && <div className="run-progress" role="status"><progress max={100} value={job.percent} aria-label={label} /><small>{job.text}</small></div>}
      {running && !own && <small>{NAMES[job.kind]} is running.</small>}
      {!running && failed && <p className="field-error" role="alert">{failed}</p>}
      {!running && !failed && own && job.state === "stopped" && <small>Stopped. Nothing was saved.</small>}
    </div>
  );
}

export function History({ records, id, pick }: { records: RecordInfo[]; id: string | null; pick: (id: string) => void }) {
  if (!records.length) return null;
  return (
    <div className="shown">
      <label>Result from <select value={id ?? ""} onChange={(e) => pick(e.target.value)}>{records.map((item) => <option key={item.id} value={item.id}>{new Date(item.at * 1000).toLocaleString()}{item.target && `, ${item.target}`}</option>)}</select></label>
      {id && <SaveReport record={id} />}
    </div>
  );
}

export function SaveReport({ record, assessment, label = "Save report" }: { record?: string; assessment?: string; label?: string }) {
  const [text, setText] = useState("");
  const save = () => post<{ path: string }>("report", { record, assessment }).then((answer) => setText(`Saved as ${answer.path}`), (problem) => setText((problem as Error).message));
  return <><Button onClick={() => void save()}>{label}</Button>{text && <small className="saved" role="status">{text}</small>}</>;
}

export function Notices({ items }: { items: Notice[] }) {
  const tones = { good: "good", warn: "part", bad: "bad", none: "none" };
  return <ul className="notices">{items.map((item) => <li key={item.title}><p className="status" data-tone={tones[item.state]}><strong>{item.title}</strong></p><p>{item.text}</p></li>)}</ul>;
}

const RISKS = { high: "High", medium: "Medium", low: "Low", info: "Information" };
export function Findings({ items }: { items: Finding[] }) {
  if (!items.length) return <p>No findings. This covers only what was checked, and doesn't prove that a system is secure.</p>;
  return (
    <ul className="findings">
      {items.map((item, i) => (
        <li key={i}>
          <h3><span className="risk" data-risk={item.risk}>{RISKS[item.risk]}</span> {item.title}</h3>
          <p>{item.why}</p>
          <p><strong>What to do:</strong> {item.fix}</p>
          {item.evidence && <p className="hint">Seen: {item.evidence}</p>}
        </li>
      ))}
    </ul>
  );
}

export function usable(assessment: Assessment, method: string): boolean {
  const now = Date.now() / 1000;
  return !assessment.closed && assessment.starts <= now && now <= assessment.ends && assessment.methods.includes(method);
}

/** Chooses an approved target. There is no way to type another one here. */
export function Scoped({ kind, label, fits, go }: { kind: "inventory" | "website"; label: string; fits: (target: string) => boolean; go: (page: "assessments") => void }) {
  const { data, error } = useAnswer<Assessment[]>("assessments");
  const [choice, setChoice] = useState("");
  const options = (data ?? []).filter((item) => usable(item, kind)).flatMap((item) => item.targets.filter(fits).map((target) => ({ key: `${item.id} ${target}`, id: item.id, target, name: item.name })));
  const picked = options.find((option) => option.key === choice) ?? options[0];
  if (error) return <p className="field-error" role="alert">{error}</p>;
  if (data && !options.length) {
    return (
      <div className="needs">
        <TriangleAlert aria-hidden />
        <div><p><strong>This check needs an assessment.</strong> It contacts other systems, so first write down which ones, who allowed it, and when.</p><Button onClick={() => go("assessments")}>Go to Assessments</Button></div>
      </div>
    );
  }
  return (
    <div className="scoped">
      <Field label="Approved target">{(props) => <select {...props} value={picked?.key ?? ""} onChange={(e) => setChoice(e.target.value)}>{options.map((option) => <option key={option.key} value={option.key}>{option.target} ({option.name})</option>)}</select>}</Field>
      <Runner kind={kind} label={label} target={picked?.target} assessment={picked?.id} disabled={!picked} />
    </div>
  );
}

export const At = ({ at }: { at: number }) => <When at={iso(at)} />;
