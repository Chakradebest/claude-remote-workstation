import { Ellipsis, X, type LucideIcon } from "lucide-react";
import { useEffect, useId, useRef, useState, type ComponentProps, type ReactNode } from "react";
import type { Errors } from "../core/validate";
import { exact, when } from "./time";

type ButtonProps = ComponentProps<"button"> & { look?: "primary" | "neutral" | "quiet" | "danger"; icon?: LucideIcon };
export function Button({ look = "neutral", icon: Icon, children, className = "", ...rest }: ButtonProps) {
  return (
    <button type="button" className={`button ${look} ${className}`} {...rest}>
      {Icon && <Icon aria-hidden />}
      {children}
    </button>
  );
}
export function IconButton({ label, icon: Icon, className = "", ...rest }: ComponentProps<"button"> & { label: string; icon: LucideIcon }) {
  return (
    <button type="button" className={`icon-button ${className}`} aria-label={label} title={label} {...rest}>
      <Icon aria-hidden />
    </button>
  );
}

/** A native dialog: it keeps focus inside and gives it back when it closes. */
export function Dialog({ title, onClose, children, footer, onSubmit }: {
  title: string; onClose: () => void; children: ReactNode; footer: ReactNode; onSubmit?: () => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const heading = useId();
  useEffect(() => {
    const dialog = ref.current!;
    const before = document.activeElement;
    dialog.showModal();
    return () => {
      dialog.close();
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    };
  }, []);
  return (
    <dialog ref={ref} className="dialog pane" aria-labelledby={heading} onCancel={(event) => { event.preventDefault(); onClose(); }}>
      <form noValidate onSubmit={(event) => { event.preventDefault(); onSubmit?.(); }}>
        <header>
          <h2 id={heading}>{title}</h2>
          <IconButton label="Close" icon={X} onClick={onClose} />
        </header>
        <div className="dialog-body">{children}</div>
        <footer>{footer}</footer>
      </form>
    </dialog>
  );
}

export function Confirm({ title, action, onConfirm, onClose, children }: {
  title: string; action: string; onConfirm: () => void; onClose: () => void; children: ReactNode;
}) {
  return (
    <Dialog title={title} onClose={onClose} onSubmit={() => { onConfirm(); onClose(); }}
      footer={<><Button autoFocus onClick={onClose}>Cancel</Button><Button look="danger" type="submit">{action}</Button></>}>
      <p>{children}</p>
    </Dialog>
  );
}

/** A label, a control, and what is wrong with it. */
export function Field({ label, error, hint, children }: {
  label: string; error?: string; hint?: ReactNode;
  children: (props: { id: string; "aria-invalid": boolean; "aria-describedby": string | undefined }) => ReactNode;
}) {
  const id = useId();
  const described = [error && `${id}-error`, hint && `${id}-hint`].filter(Boolean).join(" ") || undefined;
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      {children({ id, "aria-invalid": Boolean(error), "aria-describedby": described })}
      {error && <p className="field-error" id={`${id}-error`}>{error}</p>}
      {hint && <p className="hint" id={`${id}-hint`}>{hint}</p>}
    </div>
  );
}

/** After a refused form, moves to the first field that needs attention. */
export function useErrors() {
  const [errors, setErrors] = useState<Errors>({});
  useEffect(() => {
    if (Object.keys(errors).length) document.querySelector<HTMLElement>('dialog [aria-invalid="true"]')?.focus();
  }, [errors]);
  return [errors, setErrors] as const;
}

export function Segmented<T extends string>({ label, value, options, onChange }: {
  label: string; value: T; options: { value: T; label: string }[]; onChange: (value: T) => void;
}) {
  const name = useId();
  return (
    <fieldset className="segmented">
      <legend className="hidden">{label}</legend>
      {options.map((option) => (
        <label key={option.value}>
          <input type="radio" name={name} checked={option.value === value} onChange={() => onChange(option.value)} />
          <span>{option.label}</span>
        </label>
      ))}
    </fieldset>
  );
}

export interface MenuItem {
  label: string;
  icon: LucideIcon;
  danger?: boolean;
  onSelect: () => void;
}
export function Menu({ label, items, icon = Ellipsis }: { label: string; items: MenuItem[]; icon?: LucideIcon }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const focusItem = (index: number) => {
    const all = root.current?.querySelectorAll<HTMLElement>('[role="menuitem"]');
    if (all?.length) all[(index + all.length) % all.length]!.focus();
  };
  useEffect(() => {
    if (!open) return;
    focusItem(0);
    const outside = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, [open]);
  const close = () => {
    root.current?.querySelector<HTMLElement>("button")?.focus();
    setOpen(false);
  };
  return (
    <div className="menu" ref={root}
      onBlur={(event) => { if (event.relatedTarget && !root.current?.contains(event.relatedTarget)) setOpen(false); }}
      onKeyDown={(event) => {
        if (!open) return;
        const all = [...root.current!.querySelectorAll('[role="menuitem"]')];
        const at = all.indexOf(document.activeElement!);
        const moves: Record<string, () => void> = {
          ArrowDown: () => focusItem(at + 1), ArrowUp: () => focusItem(at - 1), Home: () => focusItem(0), End: () => focusItem(-1), Escape: close,
        };
        if (event.key === "Tab") setOpen(false);
        const move = moves[event.key];
        if (move) { event.preventDefault(); event.stopPropagation(); move(); }
      }}>
      <IconButton label={label} icon={icon} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)} />
      {open && (
        <div role="menu" aria-label={label} className="menu-items pane">
          {items.map(({ label: text, icon: Icon, danger, onSelect }) => (
            <button key={text} type="button" role="menuitem" tabIndex={-1} className={danger ? "danger-text" : ""} onClick={() => { close(); onSelect(); }}>
              <Icon aria-hidden />{text}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

export function Empty({ icon: Icon, title, children, action }: { icon: LucideIcon; title: string; children: ReactNode; action?: ReactNode }) {
  return (
    <div className="empty">
      <Icon aria-hidden />
      <h2>{title}</h2>
      <p>{children}</p>
      {action}
    </div>
  );
}

export function PageHeader({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <header className="page-header">
      <h1 tabIndex={-1}>{title}</h1>
      <div className="page-actions">{children}</div>
    </header>
  );
}

export const When = ({ at }: { at: string }) => <time dateTime={at} title={exact(at)}>{when(at)}</time>;

export function ActivityList({ items, empty }: { items: { id: string; at: string; text: string }[]; empty: string }) {
  if (!items.length) return <p className="hint">{empty}</p>;
  return (
    <ol className="activity">
      {items.map((item) => <li key={item.id}><span>{item.text}</span><When at={item.at} /></li>)}
    </ol>
  );
}
