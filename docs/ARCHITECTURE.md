# Architecture

```
React interface  ──commands──>  Rust side  ──>  data file, programs, network, file dialogs
   src/                          src-tauri/src/
```

| Part | Does |
|---|---|
| `src/core` | The data's shape, validation, upgrades, import and export. No interface code |
| `src/backend` | Everything the interface may ask of the computer, and the text for each error. `browser.ts` stands in during tests |
| `src/app` | The store, pages, themes |
| `src/features` | One file per page |
| `src/ui` | Shared components and device drawings |
| `src-tauri/src/storage.rs` | Reads and writes the data file |
| `src-tauri/src/launch.rs` | Finds and starts programs |
| `src-tauri/src/network.rs` | Checks a connection |

| `link/` | The encrypted connection, pairing, discovery and file transfer. Shared by the app and the agent |
| `agent/` | The service on a Linux device, its `.deb` and the USB setup |
| `src-tauri/src/remote` | Keeps connections to paired devices, moves files, runs terminals |

## Rules

- **Launching takes an ID, not a command.** Rust reads the shortcut from the saved file, finds the program and starts it without a shell. The interface can't name a program to run.
- **`{host}` is the only replacement.** It must look like a host name or IP address, and can't start with a dash, or a program would read it as an option.
- **Only paired devices are connected by themselves.** For others, a check opens one TCP connection to the port in the profile, then closes it.
- **The interface can't name a local file.** The Rust side shows the system's file window for every transfer.
- **Saving can't leave half a file.** The app writes a second file, then swaps it in. The previous save becomes the backup, but only if it is readable.
- **Unreadable is not the same as empty.** If the data can't be read, the app stops and says so. A damaged file is set aside before the backup is used.
- **Upgrades keep the old file** as `workstation.v1.json`. Data from a newer version is never overwritten.
- **Profile files hold devices and projects only.** Shortcuts would let a file from elsewhere add programs. Addresses, folders, notes and tasks are left out unless chosen.

## Connections

- **Encryption:** the Noise protocol (XX, X25519, ChaCha20-Poly1305). Each side has its own key and checks the other's. There are no certificates, because the Chromebooks' clocks can be months off.
- **Pairing:** SPAKE2 with a six-digit code that the device shows for 5 minutes and 3 tries. It is tied to both keys and to the connection, so someone in between can't use it.
- **Keys:** the app's is encrypted by Windows for this account, in `identity.key`. Paired devices are in `paired.json`. Neither is ever in the profile data or an export.
- **Finding devices:** every 3 seconds the app asks on allowed Ethernet and Wi-Fi ports, UDP port 47800. An answer proves nothing by itself.
- **A cable without a router:** both ends use the IPv6 address every port gives itself. The package adds a NetworkManager profile that keeps it.
- **Choosing a way:** Ethernet before Wi-Fi. A lost cable is noticed within a second. Files continue where they stopped, terminals keep running on the device for half an hour.
- **Rights:** the agent runs as the normal user, never as root. The one exception is restarting the device, allowed by a polkit rule. Files are limited to the home folder, to prevent accidents: a terminal can reach more.

## Changing the data

Raise `SCHEMA_VERSION` in `model.ts` and add a step to `migrations` in `stored.ts`. New settings with a default need only `readSettings`.

## Future projects

Hardware Hub, Fire TV Experience, router profiles, Blender VFX Studio and Redmi Note 8 Pro are project entries marked as planned. Each will be its own application or folder, linked from its entry. To give one a page here, add a file in `src/features` and a line to `PAGES` in `app.tsx`.
