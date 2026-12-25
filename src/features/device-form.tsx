import { useState } from "react";
import { useStore } from "../app/store";
import { DEVICE_KINDS, emptyHardware, newId, type Device, type DeviceKind } from "../core/model";
import { checkDevice } from "../core/validate";
import { Button, Confirm, Dialog, Field, useErrors } from "../ui";

export function DeviceForm({ device, part = "profile", onClose }: { device?: Device; part?: "profile" | "hardware"; onClose: () => void }) {
  const store = useStore();
  const [draft, setDraft] = useState(() => {
    const start = device ?? { id: newId(), name: "", kind: "laptop" as DeviceKind, os: "", description: "", address: "", port: 22, favorite: false, hardware: emptyHardware(), updatedAt: "" };
    return { ...start, port: String(start.port), accessories: start.hardware.accessories.join("\n") };
  });
  const [errors, setErrors] = useErrors();
  const set = (change: Partial<typeof draft>) => setDraft({ ...draft, ...change });
  const setHardware = (change: Partial<Device["hardware"]>) => set({ hardware: { ...draft.hardware, ...change } });

  const submit = () => {
    const { accessories, port, ...rest } = draft;
    const result = checkDevice({
      ...rest, port: /^\d+$/.test(port.trim()) ? Number(port) : Number.NaN, updatedAt: new Date().toISOString(),
      hardware: { ...draft.hardware, accessories: accessories.split("\n") },
    });
    if (!result.ok) return setErrors(result.errors);
    const next = result.value;
    store.update(
      (data) => ({ ...data, devices: device ? data.devices.map((item) => (item.id === next.id ? next : item)) : [...data.devices, next] }),
      { text: device ? (part === "hardware" ? `Updated hardware for ${next.name}` : `Edited ${next.name}`) : `Added ${next.name}`, deviceId: next.id },
    );
    if (device && (device.address !== next.address || device.port !== next.port)) store.forgetStatus(next.id);
    onClose();
  };
  const hardwareText = (field: "model" | "architecture" | "ram" | "storage", label: string, placeholder: string) => (
    <Field label={label} error={errors[field]}>
      {(props) => <input {...props} value={draft.hardware[field]} placeholder={placeholder} onChange={(e) => setHardware({ [field]: e.target.value })} />}
    </Field>
  );
  const os = (
    <Field label="Operating system" error={errors.os}>
      {(props) => <input {...props} value={draft.os} onChange={(e) => set({ os: e.target.value })} />}
    </Field>
  );
  return (
    <Dialog title={part === "hardware" ? `Hardware of ${device?.name}` : device ? `Edit ${device.name}` : "Add device"} onClose={onClose} onSubmit={submit}
      footer={<><Button onClick={onClose}>Cancel</Button><Button look="primary" type="submit">{device ? "Save changes" : "Add device"}</Button></>}>
      {part === "profile" ? (
        <>
          <Field label="Name" error={errors.name}>
            {(props) => <input {...props} autoFocus required value={draft.name} onChange={(e) => set({ name: e.target.value })} />}
          </Field>
          <div className="pair">
            <Field label="Type" error={errors.kind}>
              {(props) => (
                <select {...props} value={draft.kind} onChange={(e) => set({ kind: e.target.value as DeviceKind })}>
                  {Object.entries(DEVICE_KINDS).map(([kind, label]) => <option key={kind} value={kind}>{label}</option>)}
                </select>
              )}
            </Field>
            {os}
          </div>
          <Field label="Description" error={errors.description}>
            {(props) => <input {...props} value={draft.description} onChange={(e) => set({ description: e.target.value })} />}
          </Field>
          <div className="pair wide-first">
            <Field label="Address (optional)" error={errors.address} hint="Host name or IP address. Needed to check the connection and to open remote tools.">
              {(props) => <input {...props} value={draft.address} placeholder="chromebook.local" spellCheck={false} onChange={(e) => set({ address: e.target.value })} />}
            </Field>
            <Field label="Port to check" error={errors.port} hint="22 for SSH, 3389 for Remote Desktop.">
              {(props) => <input {...props} inputMode="numeric" value={draft.port} onChange={(e) => set({ port: e.target.value })} />}
            </Field>
          </div>
        </>
      ) : (
        <>
          <div className="pair">
            {hardwareText("model", "Device model", "On the label underneath")}
            {hardwareText("architecture", "CPU architecture", "x86_64")}
            {hardwareText("ram", "RAM", "4 GB")}
            {hardwareText("storage", "Storage", "32 GB eMMC")}
          </div>
          {os}
          <Field label="Connected accessories" error={errors.accessories} hint="One per line.">
            {(props) => <textarea {...props} rows={3} value={draft.accessories} onChange={(e) => set({ accessories: e.target.value })} />}
          </Field>
          <Field label="Notes about future hardware projects" error={errors.notes}>
            {(props) => <textarea {...props} rows={4} value={draft.hardware.notes} onChange={(e) => setHardware({ notes: e.target.value })} />}
          </Field>
        </>
      )}
    </Dialog>
  );
}

export function RemoveDevice({ device, onClose }: { device: Device; onClose: () => void }) {
  const store = useStore();
  const { projects, shortcuts } = store.state.data;
  const linked = [...projects, ...shortcuts].filter((item) => item.deviceId === device.id).length;
  const paired = Boolean(store.state.remote.links[device.id]);
  const remove = () => {
    if (paired) void store.attempt(() => store.backend.remote.unpair(device.id));
    store.update((data) => {
      const unlink = <T extends { deviceId: string | null }>(item: T): T => (item.deviceId === device.id ? { ...item, deviceId: null } : item);
      return {
        ...data,
        settings: { ...data.settings, thisDeviceId: data.settings.thisDeviceId === device.id ? null : data.settings.thisDeviceId },
        devices: data.devices.filter((item) => item.id !== device.id),
        projects: data.projects.map(unlink),
        shortcuts: data.shortcuts.map(unlink),
      };
    }, { text: `Removed ${device.name}` });
  };
  return (
    <Confirm title={`Remove ${device.name}?`} action="Remove device" onConfirm={remove} onClose={onClose}>
      Its profile and hardware details are deleted. {linked > 0 && `${linked} linked ${linked === 1 ? "item stays" : "items stay"}, without a device. `}{paired ? "Its pairing is removed too. Files on it stay." : "Nothing changes on the device itself."}
    </Confirm>
  );
}
