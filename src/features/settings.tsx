import { Download, Upload } from "lucide-react";
import { useState } from "react";
import { useAppState, useStore } from "../app/store";
import { THEMES, colorsOf } from "../app/themes";
import type { Settings } from "../core/model";
import { applyImport, exportProfiles, readProfiles, type ImportPlan } from "../core/portable";
import { Button, Dialog, Field, PageHeader, Segmented } from "../ui";
import { useFound } from "./apps";
import { KINDS } from "./link-status";

const count = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;

export function SettingsPage() {
  const store = useStore();
  const { data, platform, remote } = useAppState();
  const { settings } = data;
  const [open, setOpen] = useState<"export" | { plan: ImportPlan } | { message: string; details: string[] } | null>(null);
  const found = useFound([settings.editor]);
  const set = (change: Partial<Settings>, delay = 0) => store.update((all) => ({ ...all, settings: { ...all.settings, ...change } }), null, delay);
  const dark = document.documentElement.dataset.theme === "dark";
  const importFile = async () => {
    const text = await store.attempt(() => store.backend.importProfiles());
    if (typeof text !== "string") return;
    const result = readProfiles(text, store.state.data);
    setOpen(result.ok ? { plan: result.plan } : result);
  };
  return (
    <>
      <PageHeader title="Settings" />
      <div className="settings">
        <section>
          <h2>Appearance</h2>
          <div className="setting">
            <span>Mode</span>
            <Segmented label="Mode" value={settings.mode} onChange={(mode) => set({ mode })} options={[{ value: "system", label: "System" }, { value: "light", label: "Light" }, { value: "dark", label: "Dark" }]} />
          </div>
          <div className="setting">
            <span>Theme</span>
            <fieldset className="swatches">
              <legend className="hidden">Theme</legend>
              {Object.entries(THEMES).map(([id, theme]) => {
                const colors = colorsOf(id, dark);
                return (
                  <label key={id}>
                    <input type="radio" name="theme" checked={settings.theme === id} onChange={() => set({ theme: id })} />
                    <span className="swatch" style={{ background: colors.canvas }}><i style={{ background: colors.surface }} /><i style={{ background: colors.primary }} /></span>
                    {theme.name}
                  </label>
                );
              })}
            </fieldset>
          </div>
          <div className="setting">
            <div><span>Surfaces</span><p className="hint">Automatic uses glass on Windows and solid on Linux, where blur can be slow.</p></div>
            <Segmented label="Surfaces" value={settings.surface} onChange={(surface) => set({ surface })} options={[{ value: "auto", label: "Automatic" }, { value: "glass", label: "Glass" }, { value: "solid", label: "Solid" }]} />
          </div>
        </section>
        <section>
          <h2>This computer</h2>
          <Field label="Which device is this?" hint="It is marked as this computer, and new projects start here.">
            {(props) => (
              <select {...props} value={settings.thisDeviceId ?? ""} onChange={(e) => set({ thisDeviceId: e.target.value || null })}>
                <option value="">Not in the list</option>
                {data.devices.map((device) => <option key={device.id} value={device.id}>{device.name}</option>)}
              </select>
            )}
          </Field>
          <Field label="Editor for project folders" hint={!settings.editor.trim() ? "Enter a program, such as code for VS Code." : found[settings.editor] === false ? "Not found on this computer. Check the name, or browse to it." : "A program's name, such as code for VS Code, or the full path to it."}>
            {(props) => (
              <div className="with-button">
                <input {...props} spellCheck={false} value={settings.editor} onChange={(e) => set({ editor: e.target.value }, 400)} />
                <Button onClick={async () => { const editor = await store.attempt(() => store.backend.pickProgram()); if (editor) set({ editor }); }}>Browse</Button>
              </div>
            )}
          </Field>
        </section>
        <section>
          <h2>Connections</h2>
          <p>Where to look for your devices. A cable is always preferred, and Wi-Fi takes over without one. Everything is encrypted, and only paired devices are used.</p>
          <label className="check"><input type="checkbox" checked={settings.searchEthernet} onChange={() => set({ searchEthernet: !settings.searchEthernet })} /><span>Ethernet, including a cable straight to a device</span></label>
          <label className="check"><input type="checkbox" checked={settings.searchWifi} onChange={() => set({ searchWifi: !settings.searchWifi })} /><span>Wi-Fi</span></label>
          <ul className="ports">
            {remote.ports.filter((port) => port.up || port.kind === "ethernet").map((port) => <li key={port.index} className="status" data-tone={port.up ? "good" : "none"}>{KINDS[port.kind]}: {port.hardware}, {port.up ? "connected" : "no cable"}</li>)}
          </ul>
        </section>
        <section>
          <h2>Profiles</h2>
          <p>Move devices and projects to another computer with a file. Shortcuts and settings aren't included.</p>
          <div className="buttons">
            <Button icon={Download} onClick={() => setOpen("export")}>Export</Button>
            <Button icon={Upload} onClick={() => void importFile()}>Import</Button>
          </div>
        </section>
        <section>
          <h2>About</h2>
          <p>Version {platform.version}. Your data stays on this computer, in this folder:</p>
          <code className="path">{platform.dataDir}</code>
        </section>
      </div>
      {open === "export" && <ExportDialog onClose={() => setOpen(null)} />}
      {open && typeof open === "object" && ("plan" in open ? <ImportDialog plan={open.plan} onClose={() => setOpen(null)} /> : (
        <Dialog title="Couldn't import this file" onClose={() => setOpen(null)} footer={<Button autoFocus onClick={() => setOpen(null)}>Close</Button>}>
          <p>{open.message}</p>
          {open.details.length > 0 && <ul className="details">{open.details.slice(0, 10).map((line, i) => <li key={i}>{line}</li>)}{open.details.length > 10 && <li>And {open.details.length - 10} more.</li>}</ul>}
        </Dialog>
      ))}
    </>
  );
}

function ExportDialog({ onClose }: { onClose: () => void }) {
  const store = useStore();
  const { data } = useAppState();
  const [locations, setLocations] = useState(false);
  const [notes, setNotes] = useState(false);
  const save = async () => {
    const name = await store.attempt(() => store.backend.exportProfiles(exportProfiles(data, { locations, notes })));
    if (!name) return;
    store.update((all) => all, { text: "Exported profiles" });
    store.toast(`Saved ${name}`);
    onClose();
  };
  return (
    <Dialog title="Export profiles" onClose={onClose} onSubmit={() => void save()}
      footer={<><Button onClick={onClose}>Cancel</Button><Button look="primary" type="submit">Choose where to save</Button></>}>
      <p>The file will contain {count(data.devices.length, "device")} and {count(data.projects.length, "project")}. These details are left out unless you include them:</p>
      <label className="check"><input type="checkbox" checked={locations} onChange={() => setLocations(!locations)} /><span>Network addresses and folder locations</span></label>
      <label className="check"><input type="checkbox" checked={notes} onChange={() => setNotes(!notes)} /><span>Notes and tasks</span></label>
    </Dialog>
  );
}

function ImportDialog({ plan, onClose }: { plan: ImportPlan; onClose: () => void }) {
  const store = useStore();
  const [replace, setReplace] = useState(false);
  const total = plan.devices.length + plan.projects.length;
  const fresh = total - plan.existing;
  const apply = () => {
    store.update((data) => applyImport(data, plan, replace), { text: "Imported profiles" });
    store.toast(replace && plan.existing ? `Added ${fresh} and replaced ${plan.existing}` : `Added ${count(fresh, "profile")}`);
    onClose();
  };
  return (
    <Dialog title="Import profiles" onClose={onClose} onSubmit={apply}
      footer={<><Button onClick={onClose}>Cancel</Button><Button look="primary" type="submit" disabled={!fresh && !replace}>Import</Button></>}>
      <p>This file has {count(plan.devices.length, "device")} and {count(plan.projects.length, "project")}. {plan.existing ? `${plan.existing} of them ${plan.existing === 1 ? "is" : "are"} already here.` : "All of them are new."}</p>
      <ul className="details">{[...plan.devices, ...plan.projects].slice(0, 12).map((item) => <li key={item.id}>{item.name}</li>)}{total > 12 && <li>And {total - 12} more.</li>}</ul>
      {plan.existing > 0 && <label className="check"><input type="checkbox" checked={replace} onChange={() => setReplace(!replace)} /><span>Replace the ones that are already here. Details the file leaves out are kept.</span></label>}
    </Dialog>
  );
}
