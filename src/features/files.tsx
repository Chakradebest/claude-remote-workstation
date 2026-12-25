import { ArrowUp, Download, File, Folder, FolderPlus, House, RefreshCw, RotateCcw, Upload, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { explain } from "../backend";
import type { Entry, Transfer } from "../backend/remote";
import { useAppState, useStore } from "../app/store";
import { Button, Dialog, Empty, Field, IconButton } from "../ui";
import { bytes } from "../ui/format";
import { when } from "../ui/time";

/** Where each device's list was last, so a visit to another page doesn't lose the place. */
const places = new Map<string, string>();

export function FilesTab({ deviceId, connected, start }: { deviceId: string; connected: boolean; start?: string }) {
  const store = useStore();
  const { remote } = useAppState();
  const [path, setPath] = useState(start ?? places.get(deviceId) ?? ".");
  const [listing, setListing] = useState<{ path: string; parent: string | null; entries: Entry[]; cut: boolean } | null>(null);
  const [error, setError] = useState("");
  const [naming, setNaming] = useState(false);
  const transfers = remote.transfers.filter((item) => item.deviceId === deviceId);
  const finished = transfers.filter((item) => item.upload && item.state === "done").length;

  const load = useCallback(async () => {
    try {
      const next = await store.ask(deviceId, { ask: "list", path }, "list");
      setListing(next);
      places.set(deviceId, next.path);
      setError("");
    } catch (problem) {
      setError(explain(problem));
    }
  }, [deviceId, path, store]);
  // Again after an upload, and when the device comes back.
  useEffect(() => {
    if (connected) void load();
  }, [load, connected, finished]);

  if (!connected && !listing) return <Empty icon={Folder} title="Not connected">The files appear when the device is connected.</Empty>;
  const here = listing?.path ?? path;
  return (
    <div className="files">
      <div className="files-bar">
        <IconButton icon={House} label="Home folder" disabled={!connected} onClick={() => setPath(".")} />
        <IconButton icon={ArrowUp} label="Folder above" disabled={!connected || !listing?.parent} onClick={() => setPath(listing!.parent!)} />
        <IconButton icon={RefreshCw} label="Load again" disabled={!connected} onClick={() => void load()} />
        <code>{here}</code>
        <Button icon={FolderPlus} disabled={!connected || !listing} onClick={() => setNaming(true)}>New folder</Button>
        <Button look="primary" icon={Upload} disabled={!connected || !listing} onClick={() => void store.attempt(() => store.backend.remote.upload(deviceId, here))}>Send files</Button>
      </div>
      {error && <p className="field-error" role="alert">{error}</p>}
      {listing && (listing.entries.length ? (
        <ul className="file-list">
          {listing.entries.map((entry) => (
            <li key={entry.name}>
              {entry.folder ? (
                <button type="button" className="file-name" disabled={!connected} onClick={() => setPath(`${here}/${entry.name}`)}><Folder aria-hidden /><span>{entry.name}</span></button>
              ) : <span className="file-name"><File aria-hidden /><span>{entry.name}</span></span>}
              <small>{entry.folder ? "" : bytes(entry.size)}</small>
              <small>{when(new Date(entry.modified * 1000).toISOString())}</small>
              {entry.folder ? <span /> : (
                <IconButton icon={Download} label={`Download ${entry.name}`} disabled={!connected}
                  onClick={() => void store.attempt(() => store.backend.remote.download(deviceId, `${here}/${entry.name}`, entry.size, entry.modified))} />
              )}
            </li>
          ))}
          {listing.cut && <li className="hint">Only the first 5,000 are shown.</li>}
        </ul>
      ) : <p className="hint">This folder is empty.</p>)}
      <Transfers items={transfers} />
      {naming && <NewFolder onClose={() => setNaming(false)} onSave={async (name) => { await store.ask(deviceId, { ask: "make-folder", path: `${here}/${name}` }, "done"); await load(); }} />}
    </div>
  );
}

function NewFolder({ onSave, onClose }: { onSave: (name: string) => Promise<void>; onClose: () => void }) {
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const submit = async () => {
    const text = name.trim();
    if (!text || text.includes("/") || text === "." || text === "..") return setError("Enter a name without a slash.");
    try {
      await onSave(text);
      onClose();
    } catch (problem) {
      setError(explain(problem));
    }
  };
  return (
    <Dialog title="New folder" onClose={onClose} onSubmit={() => void submit()} footer={<><Button onClick={onClose}>Cancel</Button><Button look="primary" type="submit">Make folder</Button></>}>
      <Field label="Name" error={error}>{(props) => <input {...props} autoFocus maxLength={200} value={name} onChange={(e) => setName(e.target.value)} />}</Field>
    </Dialog>
  );
}

function describe(item: Transfer): string {
  switch (item.state) {
    case "running": return `${bytes(item.at)} of ${bytes(item.size)}`;
    case "waiting": return item.at ? "Waiting to continue" : "Waiting";
    case "done": return item.upload ? "Sent" : `Saved as ${item.saved}`;
    case "stopped": return "Stopped";
    case "exists": return "The device already has a file with this name.";
    case "failed": return explain({ code: item.code });
  }
}
function Transfers({ items }: { items: Transfer[] }) {
  const store = useStore();
  const { remote } = store.backend;
  if (!items.length) return null;
  const active = (item: Transfer) => item.state === "running" || item.state === "waiting";
  return (
    <section className="transfers">
      <header><h3>Transfers</h3>{items.some((item) => !active(item)) && <Button look="quiet" onClick={() => void remote.clearTransfers()}>Clear finished</Button>}</header>
      <ul>
        {items.map((item) => (
          <li key={item.id}>
            {item.upload ? <Upload aria-hidden /> : <Download aria-hidden />}
            <div>
              <p>{item.name}</p>
              {active(item) && <progress max={item.size || 1} value={item.at} aria-label={item.name} />}
              <small className={item.state === "failed" ? "danger-text" : ""}>{describe(item)}</small>
            </div>
            {active(item) && <IconButton icon={X} label={`Stop ${item.name}`} onClick={() => void remote.stopTransfer(item.id)} />}
            {item.state === "exists" && <Button look="danger" onClick={() => void store.attempt(() => remote.repeatTransfer(item.id, true))}>Replace it</Button>}
            {(item.state === "failed" || item.state === "stopped") && <Button icon={RotateCcw} onClick={() => void store.attempt(() => remote.repeatTransfer(item.id, false))}>Try again</Button>}
          </li>
        ))}
      </ul>
    </section>
  );
}
