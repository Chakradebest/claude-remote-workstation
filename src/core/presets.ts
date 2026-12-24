/** Starting points for shortcuts. Each uses the application's own documented options. */
export interface Preset {
  name: string;
  program: string;
  args: string[];
  help: string;
}

export const PRESETS: Record<"windows" | "linux", Preset[]> = {
  windows: [
    { name: "Remote Desktop", program: "mstsc", args: ["/v:{host}"], help: "Included with Windows. Lubuntu needs an RDP server, such as xrdp." },
    { name: "SSH terminal", program: "wt", args: ["ssh", "{host}"], help: "Uses your Windows user name. For another one, write name@{host}." },
    { name: "PuTTY", program: "putty", args: ["-ssh", "{host}"], help: "Asks for the user name and password itself." },
    { name: "RustDesk", program: "C:\\Program Files\\RustDesk\\rustdesk.exe", args: [], help: "Opens RustDesk. Choose the device there." },
    { name: "AnyDesk", program: "C:\\Program Files (x86)\\AnyDesk\\AnyDesk.exe", args: [], help: "Opens AnyDesk. Choose the device there." },
  ],
  linux: [
    { name: "Remmina", program: "remmina", args: ["-c", "rdp://{host}"], help: "Opens an RDP connection. Remmina asks for the password." },
    { name: "SSH terminal", program: "qterminal", args: ["-e", "ssh {host}"], help: "QTerminal comes with Lubuntu. For another user, write name@{host}." },
    { name: "QTerminal", program: "qterminal", args: [], help: "Opens a terminal on this computer." },
    { name: "RustDesk", program: "rustdesk", args: [], help: "Opens RustDesk. Choose the device there." },
  ],
};
