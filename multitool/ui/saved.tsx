import { KeyRound, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { Button, Confirm, Empty, PageHeader } from "../../src/ui";
import { post } from "./api";
import type { Go } from "./main";
import { At, useAnswer } from "./parts";

interface Saved { id: string; name: string; used: number; active: boolean; automatic: boolean; band: string; protected: boolean; hasPassword: boolean }

/** Shown for half a minute, so that it isn't left on the screen. */
function Password({ id, name }: { id: string; name: string }) {
  const [text, setText] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!text) return;
    const timer = setTimeout(() => setText(""), 30000);
    return () => clearTimeout(timer);
  }, [text]);
  const show = async () => {
    setBusy(true);
    try {
      setText((await post<{ password: string }>(`wifi/saved/${id}/password`)).password);
      setError("");
    } catch (problem) {
      setError((problem as Error).message);
    }
    setBusy(false);
  };
  return (
    <>
      {text ? <><code className="secret">{text}</code><Button aria-label={`Hide the password of ${name}`} onClick={() => setText("")}>Hide</Button></> : <Button disabled={busy} aria-label={`Show the password of ${name}`} onClick={() => void show()}>{busy ? "Asking" : "Show password"}</Button>}
      {error && <p className="field-error" role="alert">{error}</p>}
    </>
  );
}

export function SavedPage({ go }: { go: Go }) {
  const { data, error, load } = useAnswer<Saved[]>("wifi/saved");
  const [removing, setRemoving] = useState<Saved | null>(null);
  const [problem, setProblem] = useState("");
  const forget = (item: Saved) => void post(`wifi/saved/${item.id}/delete`).then(() => { setProblem(""); return load(); }, (reason) => setProblem((reason as Error).message));
  return (
    <>
      <PageHeader title="Saved Wi-Fi" />
      <p>Networks this computer remembers and joins by itself. The system may ask for your password before it shows or deletes one.</p>
      {(error || problem) && <p className="field-error" role="alert">{error || problem}</p>}
      {data && !data.length && <Empty icon={KeyRound} title="No saved networks" action={<Button onClick={() => go("wifi")}>Go to Wi-Fi</Button>}>A network is saved when you join it.</Empty>}
      {data && data.length > 0 && (
        <table className="grid-table">
          <thead><tr><th>Network</th><th>Last used</th><th>Password</th><th><span className="hidden">Actions</span></th></tr></thead>
          <tbody>{data.map((item) => (
            <tr key={item.id}>
              <td>{item.name}{item.active && " (connected)"}<small>{item.band ? `Only ${item.band} GHz` : "2.4 or 5 GHz, automatic"}{!item.automatic && ", not joined by itself"}</small></td>
              <td>{item.used ? <At at={item.used} /> : "Never"}</td>
              <td className="password">{item.hasPassword ? <Password id={item.id} name={item.name} /> : item.protected ? "Uses a login" : "None"}</td>
              <td className="row-actions"><Button icon={Trash2} aria-label={`Delete ${item.name}`} onClick={() => setRemoving(item)}>Delete</Button></td>
            </tr>
          ))}</tbody>
        </table>
      )}
      {removing && <Confirm title={`Delete ${removing.name}?`} action="Delete network" onClose={() => setRemoving(null)} onConfirm={() => forget(removing)}>{removing.active ? "You are connected to it, and the connection ends. " : ""}Its password is deleted from this computer too. To join it again, you need the password.</Confirm>}
    </>
  );
}
