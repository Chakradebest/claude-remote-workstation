import { Cpu, Link2, MonitorSmartphone, PanelsTopLeft, Pencil, Play, Plus, RefreshCw, Search, Star, Trash2 } from "lucide-react";
import { useState } from "react";
import type { Link } from "../backend/remote";
import type { Extra, Page } from "../app/app";
import { useAppState, useStore, type Status } from "../app/store";
import type { Device } from "../core/model";
import { ActivityList, Button, Empty, IconButton, Menu, PageHeader } from "../ui";
import { DeviceArt } from "../ui/device-art";
import { clock } from "../ui/time";
import { ConnectDialog } from "./connect";
import { DeviceForm, RemoveDevice } from "./device-form";
import { linkStatus } from "./link-status";

/** Always in words. The dot only repeats them. */
function describe(device: Device, isThis: boolean, link?: Link, status?: Status): [tone: string, text: string] {
  if (isThis) return ["good", "This computer"];
  if (link) return linkStatus(link);
  if (!device.address) return ["none", "No address set"];
  if (!status) return ["none", "Not checked"];
  if (status.state === "checking") return ["busy", "Checking"];
  const at = clock(status.at);
  return {
    open: ["good", `Reachable at ${at}`],
    "port-closed": ["part", `On, but port ${device.port} is closed, ${at}`],
    "no-answer": ["bad", `No answer at ${at}`],
    "unknown-name": ["bad", `Address not found at ${at}`],
  }[status.state] as [string, string];
}

type Open = { what: "add" } | { what: "connect"; device?: Device } | { what: "edit" | "hardware" | "remove"; device: Device } | null;

export function DevicesPage({ go }: { go: (page: Page, id?: string, extra?: Extra) => void }) {
  const store = useStore();
  const { data, status, remote } = useAppState();
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState<Open>(null);
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = data.devices
    .filter((device) => {
      const text = [device.name, device.os, device.description, device.address, device.hardware.model].join(" ").toLowerCase();
      return words.every((word) => text.includes(word));
    })
    .sort((a, b) => Number(b.favorite) - Number(a.favorite));
  const checkable = data.devices.filter((device) => device.address && device.id !== data.settings.thisDeviceId && !remote.links[device.id]);
  const tasks = data.projects.flatMap((project) => project.tasks.filter((task) => !task.done).map((task) => ({ project, task })));
  const close = () => setOpen(null);

  return (
    <>
      <PageHeader title="Devices">
        <label className="search">
          <Search aria-hidden />
          <input type="search" placeholder="Search devices" aria-label="Search devices" value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
        {checkable.length > 0 && <Button icon={RefreshCw} onClick={() => checkable.forEach((device) => void store.check(device.id))}>Check all</Button>}
        <Button icon={Plus} onClick={() => setOpen({ what: "add" })}>Add device</Button>
        <Button look="primary" icon={Link2} onClick={() => setOpen({ what: "connect" })}>Connect device</Button>
      </PageHeader>

      {!data.devices.length ? (
        <Empty icon={MonitorSmartphone} title="No devices yet" action={<Button icon={Plus} onClick={() => setOpen({ what: "add" })}>Add your first device</Button>}>
          Add a computer, TV stick or other hardware to keep its details and projects together.
        </Empty>
      ) : !shown.length ? (
        <Empty icon={Search} title={`No device matches “${query}”`} action={<Button onClick={() => setQuery("")}>Clear search</Button>}>
          Search looks at names, systems, descriptions, addresses and models.
        </Empty>
      ) : (
        <ul className="shelf">
          {shown.map((device) => {
            const isThis = device.id === data.settings.thisDeviceId;
            const link = remote.links[device.id];
            const [tone, text] = describe(device, isThis, link, status[device.id]);
            const shortcuts = data.shortcuts.filter((item) => item.deviceId === device.id);
            return (
              <li key={device.id} className="device">
                <div className="stand"><DeviceArt kind={device.kind} /></div>
                <div className="device-title">
                  <h2>{device.name}</h2>
                  <IconButton icon={Star} label={`Favorite ${device.name}`} className="star" aria-pressed={device.favorite}
                    onClick={() => store.update((all) => ({ ...all, devices: all.devices.map((item) => (item.id === device.id ? { ...item, favorite: !item.favorite } : item)) }))} />
                  <Menu label={`More for ${device.name}`} items={[
                    { label: "Edit", icon: Pencil, onSelect: () => setOpen({ what: "edit", device }) },
                    ...(isThis || link ? [] : [{ label: "Connect", icon: Link2, onSelect: () => setOpen({ what: "connect", device }) }]),
                    { label: "Hardware", icon: Cpu, onSelect: () => go("hardware", device.id) },
                    { label: "Remove", icon: Trash2, danger: true, onSelect: () => setOpen({ what: "remove", device }) },
                  ]} />
                </div>
                <p className="device-os">{device.os || "No operating system set"}</p>
                <p className="status" data-tone={tone} role="status">{text}</p>
                {device.description && <p className="device-description">{device.description}</p>}
                {(!isThis || shortcuts.length > 0) && (
                  <div className="device-actions">
                    {link && <Button icon={PanelsTopLeft} aria-label={`Open ${device.name}`} onClick={() => go("device", device.id)}>Open</Button>}
                    {!isThis && !link && (device.address
                      ? <Button icon={RefreshCw} disabled={status[device.id]?.state === "checking"} aria-label={`Check ${device.name}`} onClick={() => void store.check(device.id)}>Check</Button>
                      : <Button aria-label={`Add an address for ${device.name}`} onClick={() => setOpen({ what: "edit", device })}>Add address</Button>)}
                    {shortcuts.map((item) => <Button key={item.id} icon={Play} aria-label={`Open ${item.name}`} onClick={() => void store.launch(item.id)}>{item.name}</Button>)}
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      )}

      <div className="columns">
        <section>
          <h2>Open tasks</h2>
          {tasks.length ? (
            <ul className="open-tasks">
              {tasks.slice(0, 8).map(({ project, task }) => (
                <li key={task.id}><button type="button" onClick={() => go("projects", project.id)}><span>{task.text}</span><small>{project.name}</small></button></li>
              ))}
              {tasks.length > 8 && <li className="hint">And {tasks.length - 8} more in Projects.</li>}
            </ul>
          ) : <p className="hint">Tasks you add to a project appear here.</p>}
        </section>
        <section>
          <h2>Recent activity</h2>
          <ActivityList items={data.activity.slice(0, 8)} empty="Changes and opened applications appear here." />
        </section>
      </div>

      {open?.what === "connect" && <ConnectDialog device={open.device} onClose={close} onDone={(id) => { close(); go("device", id); }} />}
      {open?.what === "add" && <DeviceForm onClose={close} />}
      {open?.what === "edit" && <DeviceForm device={open.device} onClose={close} />}
      {open?.what === "remove" && <RemoveDevice device={open.device} onClose={close} />}
    </>
  );
}
