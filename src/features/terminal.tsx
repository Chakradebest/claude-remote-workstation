import "@xterm/xterm/css/xterm.css";
import type { FitAddon } from "@xterm/addon-fit";
import type { Terminal } from "@xterm/xterm";
import { SquareTerminal, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { explain, type Backend } from "../backend";
import type { TerminalNews } from "../backend/remote";
import { useStore } from "../app/store";
import { Button, Confirm, Empty } from "../ui";

type Phase = "opening" | "ready" | "waiting" | "ended";

/** One terminal per device. It lives outside the page, so looking at files doesn't end it. */
class Live {
  phase: Phase = "opening";
  message = "";
  id: number | null = null;
  readonly element = document.createElement("div");
  private listeners = new Set<() => void>();
  private terminal?: Terminal;
  private fitter?: FitAddon;

  constructor(private backend: Backend, private deviceId: string) {
    this.element.className = "terminal-screen";
    void this.start();
  }
  subscribe(listener: () => void) {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  }
  private set(phase: Phase, message = "") {
    this.phase = phase;
    this.message = message;
    for (const listener of this.listeners) listener();
  }

  private async start() {
    const [{ Terminal }, { FitAddon }] = await Promise.all([import("@xterm/xterm"), import("@xterm/addon-fit")]);
    const terminal = new Terminal({ fontFamily: '"Cascadia Mono", Consolas, "DejaVu Sans Mono", monospace', fontSize: 13, scrollback: 5000, cursorBlink: false, theme: colors() });
    this.terminal = terminal;
    this.fitter = new FitAddon();
    terminal.loadAddon(this.fitter);
    terminal.open(this.element);
    // As in Windows Terminal: copy when text is selected, otherwise Ctrl+C reaches the device.
    terminal.attachCustomKeyEventHandler((event) => {
      if (!event.ctrlKey || event.altKey) return true;
      const key = event.key.toLowerCase();
      return !(key === "v" || (key === "c" && terminal.hasSelection()) || /^[1-5]$/.test(key));
    });
    this.fit();
    if (this.element.isConnected) terminal.focus();
    terminal.onData((text) => {
      if (this.id !== null && this.phase === "ready") void this.backend.remote.writeTerminal(this.id, text).catch(() => {});
    });
    terminal.onResize((size) => {
      if (this.id !== null) void this.backend.remote.resizeTerminal(this.id, size).catch(() => {});
    });
    try {
      this.id = await this.backend.remote.openTerminal(this.deviceId, { rows: terminal.rows, cols: terminal.cols }, (news) => this.receive(news));
    } catch (problem) {
      this.set("ended", explain(problem));
    }
  }
  private receive(news: TerminalNews) {
    if (news instanceof ArrayBuffer) return this.terminal?.write(new Uint8Array(news));
    if (news.state === "ready") {
      // What the screen showed comes again.
      this.terminal?.reset();
      this.set("ready");
    } else if (news.state === "waiting") this.set("waiting");
    else this.set("ended", news.code ? explain({ code: news.code }) : "");
  }
  fit() {
    if (this.element.isConnected && this.element.clientWidth) this.fitter?.fit();
  }
  recolor() {
    if (this.terminal) this.terminal.options.theme = colors();
  }
  focus() {
    this.terminal?.focus();
  }
  end() {
    if (this.id !== null) void this.backend.remote.closeTerminal(this.id).catch(() => {});
    this.terminal?.dispose();
  }
}
const live = new Map<string, Live>();

function colors() {
  const style = getComputedStyle(document.documentElement);
  const color = (name: string) => style.getPropertyValue(name).trim();
  return { background: color("--surface"), foreground: color("--text"), cursor: color("--accent"), cursorAccent: color("--surface"), selectionBackground: `${color("--accent")}55` };
}

export function TerminalTab({ deviceId, name, connected }: { deviceId: string; name: string; connected: boolean }) {
  const store = useStore();
  const place = useRef<HTMLDivElement>(null);
  const [current, setCurrent] = useState(live.get(deviceId));
  const [asking, setAsking] = useState(false);
  const [, redraw] = useState(0);

  useEffect(() => {
    if (!current) return;
    place.current?.append(current.element);
    current.fit();
    current.recolor();
    current.focus();
    const stop = current.subscribe(() => {
      redraw((n) => n + 1);
      if (current.phase === "ready") current.fit();
    });
    const resizing = new ResizeObserver(() => current.fit());
    resizing.observe(place.current!);
    const coloring = new MutationObserver(() => current.recolor());
    coloring.observe(document.documentElement, { attributeFilter: ["style", "data-theme"] });
    return () => {
      stop();
      resizing.disconnect();
      coloring.disconnect();
      current.element.remove();
    };
  }, [current]);

  const open = () => {
    live.get(deviceId)?.end();
    const next = new Live(store.backend, deviceId);
    live.set(deviceId, next);
    setCurrent(next);
    store.update((data) => data, { text: `Opened a terminal on ${name}`, deviceId });
  };
  const close = () => {
    current?.end();
    live.delete(deviceId);
    setCurrent(undefined);
  };
  if (!current) {
    return (
      <Empty icon={SquareTerminal} title="No terminal open" action={<Button look="primary" icon={SquareTerminal} disabled={!connected} onClick={open}>Open terminal</Button>}>
        You work as your normal user on {name}. Commands that change the system ask for its password there.
      </Empty>
    );
  }
  const status: Record<Phase, [string, string]> = {
    opening: ["busy", "Opening"], ready: ["good", "Open"], waiting: ["busy", "Waiting for the connection. Your programs keep running."], ended: ["none", current.message || "Ended"],
  };
  const [tone, text] = status[current.phase];
  return (
    <div className="terminal">
      <div className="terminal-bar">
        <p className="status" data-tone={tone} role="status">{text}</p>
        {current.phase === "ended"
          ? <Button icon={SquareTerminal} disabled={!connected} onClick={open}>Open a new one</Button>
          : <Button icon={X} onClick={() => setAsking(true)}>Close terminal</Button>}
      </div>
      <div className="terminal-place" ref={place} />
      <p className="hint">Ctrl+C copies selected text, Ctrl+V pastes. Ctrl+1 leaves the terminal, and it stays open.</p>
      {asking && <Confirm title="Close this terminal?" action="Close terminal" onConfirm={close} onClose={() => setAsking(false)}>Programs that run in it on {name} are ended.</Confirm>}
    </div>
  );
}
