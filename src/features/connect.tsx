import { useState } from "react";
import { explain } from "../backend";
import type { FoundDevice } from "../backend/remote";
import { useAppState, useStore, type Store } from "../app/store";
import { emptyHardware, newId, type Device } from "../core/model";
import { LIMITS } from "../core/validate";
import { Button, Confirm, Dialog, Field } from "../ui";
import { KINDS } from "./link-status";

/** Fills hardware fields that are still empty with what the device says about itself. */
export async function fillHardware(store: Store, deviceId: string): Promise<number> {
  const info = await store.ask(deviceId, { ask: "info" }, "info");
  const device = store.state.data.devices.find((item) => item.id === deviceId);
  if (!device) return 0;
  const cut = (text: string) => text.slice(0, LIMITS.short);
  const known = { model: cut(info.model), architecture: cut(`${info.architecture}, ${info.cpu}`), ram: cut(info.memory), storage: cut(info.storage) };
  const hardware = { ...device.hardware };
  let filled = 0;
  for (const field of ["model", "architecture", "ram", "storage"] as const) {
    if (!hardware[field] && known[field]) {
      hardware[field] = known[field];
      filled++;
    }
  }
  const os = device.os || cut(info.os);
  if (os !== device.os) filled++;
  if (filled) {
    store.update((data) => ({ ...data, devices: data.devices.map((item) => (item.id === deviceId ? { ...item, os, hardware, updatedAt: new Date().toISOString() } : item)) }),
      { text: `Read the hardware of ${device.name}`, deviceId });
  }
  return filled;
}

export function ConnectDialog({ device, onClose, onDone }: { device?: Device; onClose: () => void; onDone: (deviceId: string) => void }) {
  const store = useStore();
  const { remote, data } = useAppState();
  const [chosen, setChosen] = useState("");
  const [profile, setProfile] = useState(device?.id ?? "");
  const [code, setCode] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const free = remote.found.filter((item) => !item.pairedTo || item.pairedTo === device?.id);
  const picked: FoundDevice | undefined = free.find((item) => item.key === chosen) ?? (free.length === 1 ? free[0] : undefined);
  const digits = code.replace(/\D/g, "");
  const profiles = data.devices.filter((item) => item.id !== data.settings.thisDeviceId && !remote.links[item.id]);

  const submit = async () => {
    if (!picked) return setError("Choose a device first.");
    if (digits.length !== 6) return setError("The code has six digits.");
    setBusy(true);
    setError("");
    try {
      const id = profile || newId();
      const reply = await store.backend.remote.pair(picked.key, digits, id);
      if (reply.reply === "problem") throw reply;
      store.update((all) => {
        const exists = all.devices.some((item) => item.id === id);
        const fresh: Device = { id, name: picked.name, kind: "laptop", os: "", description: "", address: "", port: 22, favorite: false, hardware: emptyHardware(), updatedAt: new Date().toISOString() };
        return exists ? all : { ...all, devices: [...all.devices, fresh] };
      }, { text: `Paired with ${picked.name}`, deviceId: id });
      void waitThenFill(store, id);
      onDone(id);
    } catch (problem) {
      setError(explain(problem));
      setCode("");
      setBusy(false);
    }
  };
  const wired = remote.ports.some((port) => port.kind === "ethernet" && port.up);
  return (
    <Dialog title={device ? `Connect ${device.name}` : "Connect device"} onClose={onClose} onSubmit={() => void submit()}
      footer={<><Button onClick={onClose}>Cancel</Button><Button look="primary" type="submit" disabled={busy || !free.length}>{busy ? "Connecting" : "Connect"}</Button></>}>
      <p>On the device, open <strong>Workstation Agent</strong> from the menu and show a pairing code. If it isn't there yet, run the setup from the USB stick first.</p>
      {remote.problem ? <p className="field-error">{explain({ code: "key-unreadable", detail: remote.problem })}</p> : free.length ? (
        <fieldset className="choices">
          <legend>Devices that answer</legend>
          {free.map((item) => (
            <label key={item.key}>
              <input type="radio" name="found" checked={picked?.key === item.key} onChange={() => setChosen(item.key)} />
              <span>{item.name}<small>{item.kinds.map((kind) => KINDS[kind]).join(" and ") || "Local network"}</small></span>
            </label>
          ))}
        </fieldset>
      ) : (
        <div className="searching" role="status">
          <p className="status" data-tone="busy">Looking for devices</p>
          <p className="hint">{wired ? "An Ethernet cable is connected. It can take a few seconds after plugging in." : "No Ethernet cable is connected, so only Wi-Fi is searched."} On Wi-Fi, both computers must be on the same network. Guest networks often keep devices apart.</p>
        </div>
      )}
      {free.length > 0 && (
        <div className="pair">
          <Field label="Pairing code" error={error} hint="Six digits. Spaces don't matter.">
            {(props) => <input {...props} className="pairing-code" inputMode="numeric" autoComplete="off" maxLength={7} value={code} onChange={(e) => setCode(e.target.value)} />}
          </Field>
          {!device && (
            <Field label="Profile">
              {(props) => (
                <select {...props} value={profile} onChange={(e) => setProfile(e.target.value)}>
                  <option value="">Make a new one</option>
                  {profiles.map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}
                </select>
              )}
            </Field>
          )}
        </div>
      )}
    </Dialog>
  );
}

/** Pairing is done a moment before the lasting connection is. */
async function waitThenFill(store: Store, deviceId: string) {
  for (let i = 0; i < 40; i++) {
    if (store.state.remote.links[deviceId]?.phase === "connected") {
      await fillHardware(store, deviceId).catch(() => {});
      return;
    }
    await new Promise((done) => setTimeout(done, 500));
  }
}

export function DisconnectDialog({ device, onClose }: { device: Device; onClose: () => void }) {
  const store = useStore();
  const disconnect = () =>
    void store.attempt(async () => {
      const told = await store.backend.remote.unpair(device.id);
      store.update((data) => data, { text: `Removed the pairing with ${device.name}`, deviceId: device.id });
      store.toast(told ? "Pairing removed on both sides" : `Removed here. ${device.name} wasn't reachable: open Workstation Agent on it and remove paired computers there too.`, !told);
    });
  return (
    <Confirm title={`Remove the pairing with ${device.name}?`} action="Remove pairing" onConfirm={disconnect} onClose={onClose}>
      Its terminal closes and this computer loses access. The profile and all files stay. You need a new code to connect again.
    </Confirm>
  );
}
