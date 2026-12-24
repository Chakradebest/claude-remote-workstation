import { Cpu, Pencil } from "lucide-react";
import { useEffect, useState } from "react";
import type { Page } from "../app/app";
import { useAppState } from "../app/store";
import type { Device } from "../core/model";
import { Button, Empty, PageHeader, When } from "../ui";
import { DeviceArt } from "../ui/device-art";
import { DeviceForm } from "./device-form";

export function HardwarePage({ focus, go }: { focus?: string; go: (page: Page) => void }) {
  const { data } = useAppState();
  const [editing, setEditing] = useState<Device | null>(null);
  useEffect(() => {
    if (focus) document.getElementById(`hardware-${focus}`)?.scrollIntoView({ block: "start" });
  }, [focus]);
  return (
    <>
      <PageHeader title="Hardware" />
      {!data.devices.length && (
        <Empty icon={Cpu} title="No devices yet" action={<Button onClick={() => go("devices")}>Go to Devices</Button>}>Add a device first, then record its hardware here.</Empty>
      )}
      <div className="sheets">
        {data.devices.map((device) => {
          const { model, architecture, ram, storage, accessories, notes } = device.hardware;
          const rows: [string, string][] = [["Model", model], ["CPU architecture", architecture], ["RAM", ram], ["Storage", storage], ["Operating system", device.os]];
          return (
            <section key={device.id} id={`hardware-${device.id}`} className="sheet" aria-labelledby={`title-${device.id}`}>
              <div className="sheet-side">
                <div className="stand"><DeviceArt kind={device.kind} /></div>
                <h2 id={`title-${device.id}`}>{device.name}</h2>
                <p className="hint">Last change: <When at={device.updatedAt} /></p>
                <Button icon={Pencil} aria-label={`Edit hardware of ${device.name}`} onClick={() => setEditing(device)}>Edit</Button>
              </div>
              <dl>
                {rows.map(([label, value]) => <div key={label}><dt>{label}</dt><dd className={value ? "" : "missing"}>{value || "Not recorded"}</dd></div>)}
                <div><dt>Accessories</dt><dd className={accessories.length ? "" : "missing"}>{accessories.length ? <ul>{accessories.map((item, i) => <li key={i}>{item}</li>)}</ul> : "None recorded"}</dd></div>
                <div><dt>Future projects</dt><dd className={notes ? "long" : "missing"}>{notes || "No notes"}</dd></div>
              </dl>
            </section>
          );
        })}
      </div>
      {editing && <DeviceForm device={editing} part="hardware" onClose={() => setEditing(null)} />}
    </>
  );
}
