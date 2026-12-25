import { ArrowLeft, Code, Folder, FolderOpen, FolderSync, Pencil, Plus, Trash2, X } from "lucide-react";
import { useState } from "react";
import type { Extra, Page } from "../app/app";
import { useAppState, useStore } from "../app/store";
import { newId, type Project } from "../core/model";
import { LIMITS, checkProject } from "../core/validate";
import { ActivityList, Button, Confirm, Dialog, Empty, Field, IconButton, Menu, PageHeader, Segmented, When, useErrors } from "../ui";

type Go = (page: Page, id?: string, extra?: Extra) => void;

export function ProjectsPage({ selected, select, go }: { selected?: string; select: (id?: string) => void; go: Go }) {
  const { data } = useAppState();
  const [adding, setAdding] = useState(false);
  const project = data.projects.find((item) => item.id === selected);
  const groups = [...data.devices.map((device) => ({ id: device.id as string | null, name: device.name })), { id: null, name: "No workstation" }]
    .map((group) => ({ ...group, projects: data.projects.filter((item) => item.deviceId === group.id) }))
    .filter((group) => group.projects.length);
  const add = <Button look="primary" icon={Plus} onClick={() => setAdding(true)}>Add project</Button>;
  return (
    <>
      <PageHeader title="Projects">{add}</PageHeader>
      {!data.projects.length ? (
        <Empty icon={Folder} title="No projects yet" action={<Button icon={Plus} onClick={() => setAdding(true)}>Add your first project</Button>}>
          A project keeps a folder, notes and tasks together, and can belong to a workstation.
        </Empty>
      ) : (
        <div className="split" data-open={Boolean(project)}>
          <nav aria-label="Projects" className="project-list">
            {groups.map((group) => (
              <section key={group.id ?? "none"}>
                <h2>{group.name}</h2>
                <ul>
                  {group.projects.map((item) => {
                    const left = item.tasks.filter((task) => !task.done).length;
                    return (
                      <li key={item.id}>
                        <button type="button" className="row" aria-current={item.id === selected} onClick={() => select(item.id)}>
                          <span>{item.name}</span>
                          <small>{item.stage === "planned" ? "Planned" : left ? `${left} open ${left === 1 ? "task" : "tasks"}` : "Active"}</small>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </section>
            ))}
          </nav>
          {project ? <Detail key={project.id} project={project} back={() => select()} go={go} />
            : <div className="detail none"><p className="hint">Choose a project to see its folder, tasks and notes.</p></div>}
        </div>
      )}
      {adding && <ProjectForm onClose={() => setAdding(false)} onSaved={select} />}
    </>
  );
}

function Detail({ project, back, go }: { project: Project; back: () => void; go: Go }) {
  const store = useStore();
  const { data, remote } = useAppState();
  const linked = project.deviceId && remote.links[project.deviceId] ? data.devices.find((item) => item.id === project.deviceId) : undefined;
  const [open, setOpen] = useState<"edit" | "remove" | null>(null);
  const [task, setTask] = useState("");
  const about = { projectId: project.id, deviceId: project.deviceId };
  const change = (part: Partial<Project>, text?: string, delay = 0) =>
    store.update((all) => ({
      ...all,
      projects: all.projects.map((item) => (item.id === project.id ? { ...item, ...part, updatedAt: new Date().toISOString() } : item)),
    }), text ? { text, ...about } : null, delay);
  const addTask = () => {
    const text = task.trim();
    if (!text) return;
    change({ tasks: [...project.tasks, { id: newId(), text, done: false }] }, `Added a task to ${project.name}`);
    setTask("");
  };
  const history = data.activity.filter((item) => item.projectId === project.id).slice(0, 6);
  return (
    <article className="detail" aria-labelledby="project-name">
      <Button look="quiet" icon={ArrowLeft} className="back" onClick={back}>All projects</Button>
      <div className="detail-title">
        <h2 id="project-name">{project.name}</h2>
        <Menu label={`More for ${project.name}`} items={[
          { label: "Edit", icon: Pencil, onSelect: () => setOpen("edit") },
          { label: "Remove", icon: Trash2, danger: true, onSelect: () => setOpen("remove") },
        ]} />
      </div>
      <p>{project.description || "No description"}</p>
      <p className="hint">{project.stage === "planned" ? "Planned" : "Active"}. Last change: <When at={project.updatedAt} /></p>
      <div className="folder">
        {project.folder ? <code>{project.folder}</code> : <p className="hint">No folder set</p>}
        {project.folder ? (
          <>
            <Button icon={Code} onClick={() => void store.openProject(project.id, true)}>Open in editor</Button>
            <Button icon={FolderOpen} onClick={() => void store.openProject(project.id, false)}>Show folder</Button>
            {linked && <Button icon={FolderSync} onClick={() => go("device", linked.id, { tab: "files", path: project.folder })}>Open on {linked.name}</Button>}
          </>
        ) : <Button icon={Folder} onClick={() => setOpen("edit")}>Choose folder</Button>}
      </div>

      <section>
        <h3>Tasks</h3>
        <ul className="tasks">
          {project.tasks.map((item) => (
            <li key={item.id} data-done={item.done}>
              <label>
                <input type="checkbox" checked={item.done} onChange={() =>
                  change({ tasks: project.tasks.map((other) => (other.id === item.id ? { ...other, done: !item.done } : other)) }, item.done ? `Reopened “${item.text}”` : `Finished “${item.text}”`)} />
                <span>{item.text}</span>
              </label>
              <IconButton icon={X} label={`Remove task ${item.text}`} onClick={() => change({ tasks: project.tasks.filter((other) => other.id !== item.id) })} />
            </li>
          ))}
        </ul>
        <form className="add-task" onSubmit={(event) => { event.preventDefault(); addTask(); }}>
          <input aria-label="New task" placeholder="Add a task" maxLength={LIMITS.description} value={task} onChange={(e) => setTask(e.target.value)} />
          <Button type="submit" disabled={!task.trim()}>Add</Button>
        </form>
      </section>

      <section>
        <h3><label htmlFor="notes">Notes</label></h3>
        <textarea id="notes" className="notes" maxLength={LIMITS.notes} placeholder="Decisions, links, things to remember. Don't keep passwords here." value={project.notes}
          onChange={(e) => change({ notes: e.target.value }, undefined, 500)}
          onFocus={(e) => { e.target.dataset.before = project.notes; }}
          onBlur={(e) => { if (e.target.dataset.before !== project.notes) store.update((all) => all, { text: `Changed the notes of ${project.name}`, ...about }); }} />
      </section>

      <section>
        <h3>Recent activity</h3>
        <ActivityList items={history} empty="Nothing yet." />
      </section>
      {open === "edit" && <ProjectForm project={project} onClose={() => setOpen(null)} />}
      {open === "remove" && (
        <Confirm title={`Remove ${project.name}?`} action="Remove project" onClose={() => setOpen(null)}
          onConfirm={() => { back(); store.update((all) => ({ ...all, projects: all.projects.filter((item) => item.id !== project.id) }), { text: `Removed ${project.name}` }); }}>
          Its notes and tasks are deleted from this app. The folder and its files stay where they are.
        </Confirm>
      )}
    </article>
  );
}

function ProjectForm({ project, onClose, onSaved }: { project?: Project; onClose: () => void; onSaved?: (id: string) => void }) {
  const store = useStore();
  const { data } = useAppState();
  const [draft, setDraft] = useState<Project>(project ?? { id: newId(), name: "", description: "", deviceId: data.settings.thisDeviceId, folder: "", stage: "active", notes: "", tasks: [], updatedAt: "" });
  const [errors, setErrors] = useErrors();
  const set = (change: Partial<Project>) => setDraft({ ...draft, ...change });
  const submit = () => {
    const result = checkProject({ ...draft, updatedAt: new Date().toISOString() });
    if (!result.ok) return setErrors(result.errors);
    const next = result.value;
    store.update(
      (all) => ({ ...all, projects: project ? all.projects.map((item) => (item.id === next.id ? next : item)) : [...all.projects, next] }),
      { text: `${project ? "Edited" : "Added"} ${next.name}`, projectId: next.id, deviceId: next.deviceId },
    );
    onSaved?.(next.id);
    onClose();
  };
  return (
    <Dialog title={project ? `Edit ${project.name}` : "Add project"} onClose={onClose} onSubmit={submit}
      footer={<><Button onClick={onClose}>Cancel</Button><Button look="primary" type="submit">{project ? "Save changes" : "Add project"}</Button></>}>
      <Field label="Name" error={errors.name}>{(props) => <input {...props} autoFocus required value={draft.name} onChange={(e) => set({ name: e.target.value })} />}</Field>
      <Field label="Description" error={errors.description}>{(props) => <input {...props} value={draft.description} onChange={(e) => set({ description: e.target.value })} />}</Field>
      <div className="pair">
        <Field label="Workstation">
          {(props) => (
            <select {...props} value={draft.deviceId ?? ""} onChange={(e) => set({ deviceId: e.target.value || null })}>
              <option value="">None</option>
              {data.devices.map((device) => <option key={device.id} value={device.id}>{device.name}</option>)}
            </select>
          )}
        </Field>
        <div className="field">
          <span className="label">Stage</span>
          <Segmented label="Stage" value={draft.stage} onChange={(stage) => set({ stage })} options={[{ value: "active", label: "Active" }, { value: "planned", label: "Planned" }]} />
        </div>
      </div>
      <Field label="Folder (optional)" error={errors.folder} hint="Opens only on the computer that has this folder.">
        {(props) => (
          <div className="with-button">
            <input {...props} spellCheck={false} value={draft.folder} onChange={(e) => set({ folder: e.target.value })} />
            <Button icon={FolderOpen} onClick={async () => { const folder = await store.attempt(() => store.backend.pickFolder()); if (folder) set({ folder }); }}>Browse</Button>
          </div>
        )}
      </Field>
    </Dialog>
  );
}
