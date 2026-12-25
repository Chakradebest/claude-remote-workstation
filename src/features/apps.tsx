import { AppWindow, FolderOpen, Pencil, Play, Plus, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { useAppState, useStore } from "../app/store";
import { newId, type Shortcut } from "../core/model";
import { PRESETS } from "../core/presets";
import { checkShortcut } from "../core/validate";
import { Button, Confirm, Dialog, Empty, Field, Menu, PageHeader, useErrors } from "../ui";

/** Which programs exist. Asked again when the list changes or the window comes back. */
export function useFound(programs: string[]): Record<string, boolean> {
  const store = useStore();
  const [found, setFound] = useState<Record<string, boolean>>({});
  const key = JSON.stringify([...new Set(programs)]);
  useEffect(() => {
    let current = true;
    const ask = async () => {
      const list = JSON.parse(key) as string[];
      const result = await store.backend.programsFound(list).catch(() => []);
      if (current) setFound(Object.fromEntries(list.flatMap((name, i) => (result[i] === undefined ? [] : [[name, result[i]]]))));
    };
    void ask();
    window.addEventListener("focus", ask);
    return () => { current = false; window.removeEventListener("focus", ask); };
  }, [key, store]);
  return found;
}

export function AppsPage() {
  const store = useStore();
  const { data } = useAppState();
  const [open, setOpen] = useState<{ what: "add" } | { what: "edit" | "remove"; item: Shortcut } | null>(null);
  const found = useFound(data.shortcuts.map((item) => item.program));
  const close = () => setOpen(null);
  return (
    <>
      <PageHeader title="Apps"><Button look="primary" icon={Plus} onClick={() => setOpen({ what: "add" })}>Add shortcut</Button></PageHeader>
      {data.shortcuts.length ? (
        <ul className="apps">
          {data.shortcuts.map((item) => {
            const device = data.devices.find((other) => other.id === item.deviceId);
            const missing = found[item.program] === false;
            return (
              <li key={item.id}>
                <div>
                  <h2>{item.name}</h2>
                  <p className="hint">{device ? device.name : "No device"} <code>{[item.program, ...item.args].join(" ")}</code></p>
                  {missing && <p className="status" data-tone="bad">Not found on this computer. Install it, or edit the shortcut.</p>}
                </div>
                <Button icon={Play} aria-label={`Open ${item.name}`} onClick={() => void store.launch(item.id)}>Open</Button>
                <Menu label={`More for ${item.name}`} items={[
                  { label: "Edit", icon: Pencil, onSelect: () => setOpen({ what: "edit", item }) },
                  { label: "Remove", icon: Trash2, danger: true, onSelect: () => setOpen({ what: "remove", item }) },
                ]} />
              </li>
            );
          })}
        </ul>
      ) : (
        <Empty icon={AppWindow} title="No shortcuts yet" action={<Button icon={Plus} onClick={() => setOpen({ what: "add" })}>Add a shortcut</Button>}>
          Open the remote desktop and terminal applications you already have, straight from a device.
        </Empty>
      )}
      <LubuntuGuide />
      {open?.what === "add" && <ShortcutForm onClose={close} />}
      {open?.what === "edit" && <ShortcutForm item={open.item} onClose={close} />}
      {open?.what === "remove" && (
        <Confirm title={`Remove ${open.item.name}?`} action="Remove shortcut" onClose={close}
          onConfirm={() => store.update((all) => ({ ...all, shortcuts: all.shortcuts.filter((other) => other.id !== open.item.id) }), { text: `Removed the ${open.item.name} shortcut`, deviceId: open.item.deviceId })}>
          The application itself stays installed.
        </Confirm>
      )}
    </>
  );
}

function LubuntuGuide() {
  return (
    <details className="guide">
      <summary>Prepare a Lubuntu computer for remote access</summary>
      <p><strong>For files, a terminal and monitoring, you don't need this page.</strong> Run the setup from the USB stick on the Lubuntu computer, then choose Connect device under Devices.</p>
      <p>The steps below are for other applications, such as PuTTY or Remote Desktop. They need internet on the Lubuntu computer.</p>
      <ol>
        <li><strong>For a remote terminal,</strong> install the SSH server.<code>sudo apt install openssh-server</code></li>
        <li><strong>For its desktop,</strong> install xrdp and tell it to start Lubuntu's desktop. Some people report that parts of the desktop are missing this way.<code>sudo apt install xrdp</code><code>echo startlxqt &gt; ~/.xsession</code></li>
        <li><strong>Find its address.</strong> Put the first one in the device's profile here.<code>hostname -I</code></li>
      </ol>
      <p>Then add a shortcut for the device. Sign out of the Lubuntu desktop before connecting to it with Remote Desktop, because one user can't usually run it twice. Use these on your home network only, and don't forward their ports in your router.</p>
    </details>
  );
}

function ShortcutForm({ item, onClose }: { item?: Shortcut; onClose: () => void }) {
  const store = useStore();
  const { data, platform } = useAppState();
  const presets = PRESETS[platform.os === "windows" ? "windows" : "linux"];
  const [draft, setDraft] = useState(() => ({ ...(item ?? { id: newId(), name: "", program: "", deviceId: null }), args: item?.args.join("\n") ?? "" }));
  const [help, setHelp] = useState("");
  const [errors, setErrors] = useErrors();
  const found = useFound([draft.program.trim(), ...presets.map((preset) => preset.program)]);
  const set = (change: Partial<typeof draft>) => setDraft({ ...draft, ...change });
  const submit = () => {
    const result = checkShortcut({ ...draft, args: draft.args.split("\n") });
    if (!result.ok) return setErrors(result.errors);
    const next = result.value;
    store.update(
      (all) => ({ ...all, shortcuts: item ? all.shortcuts.map((other) => (other.id === next.id ? next : other)) : [...all.shortcuts, next] }),
      { text: `${item ? "Edited" : "Added"} the ${next.name} shortcut`, deviceId: next.deviceId },
    );
    onClose();
  };
  const device = data.devices.find((other) => other.id === draft.deviceId);
  const missing = draft.program.trim() && found[draft.program.trim()] === false;
  return (
    <Dialog title={item ? `Edit ${item.name}` : "Add shortcut"} onClose={onClose} onSubmit={submit}
      footer={<><Button onClick={onClose}>Cancel</Button><Button look="primary" type="submit">{item ? "Save changes" : "Add shortcut"}</Button></>}>
      {!item && (
        <Field label="Start from" hint={help || "Fills in the fields below. You can change everything."}>
          {(props) => (
            <select {...props} autoFocus defaultValue="" onChange={(e) => {
              const preset = presets[Number(e.target.value)];
              if (!e.target.value || !preset) return setHelp("");
              setHelp(preset.help);
              set({ name: preset.name, program: preset.program, args: preset.args.join("\n") });
            }}>
              <option value="">Another application</option>
              {presets.map((preset, i) => <option key={preset.name} value={i}>{preset.name}{found[preset.program] === false ? " (not found here)" : ""}</option>)}
            </select>
          )}
        </Field>
      )}
      <div className="pair">
        <Field label="Name" error={errors.name}>{(props) => <input {...props} autoFocus={Boolean(item)} required value={draft.name} onChange={(e) => set({ name: e.target.value })} />}</Field>
        <Field label="Device" error={errors.deviceId} hint={device && !device.address && draft.args.includes("{host}") ? "This device has no address yet. Add one before you open the shortcut." : undefined}>
          {(props) => (
            <select {...props} value={draft.deviceId ?? ""} onChange={(e) => set({ deviceId: e.target.value || null })}>
              <option value="">None</option>
              {data.devices.map((other) => <option key={other.id} value={other.id}>{other.name}</option>)}
            </select>
          )}
        </Field>
      </div>
      <Field label="Program" error={errors.program} hint={missing ? "Not found on this computer. You can save it anyway." : "A program's name, or the full path to it."}>
        {(props) => (
          <div className="with-button">
            <input {...props} required spellCheck={false} value={draft.program} onChange={(e) => set({ program: e.target.value })} />
            <Button icon={FolderOpen} onClick={async () => { const program = await store.attempt(() => store.backend.pickProgram()); if (program) set({ program }); }}>Browse</Button>
          </div>
        )}
      </Field>
      <Field label="Options" error={errors.args} hint="One per line. {host} becomes the device's address. Never put a password here.">
        {(props) => <textarea {...props} className="code" rows={3} spellCheck={false} value={draft.args} onChange={(e) => set({ args: e.target.value })} />}
      </Field>
    </Dialog>
  );
}
