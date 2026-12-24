# Claude Remote Workstation

Keeps your devices, development projects and remote tools in one place. For Windows and Lubuntu.

- **Devices:** profiles with connection checks, favorites and search
- **Projects:** folders, tasks and notes, sorted by workstation
- **Apps:** shortcuts to remote desktop and terminal applications you already have
- **Hardware:** what is inside each device, and plans for it

It doesn't control other computers itself. It opens applications that do, and only when you ask. There is no account, analytics or background service.

## Install it

Download the installer for Windows (`.exe`) or Lubuntu (`.deb`) from [Releases](https://github.com/Chakradebest/claude-remote-workstation/releases).

## Build it

You need [Node.js](https://nodejs.org) 22 or newer and [Rust](https://rustup.rs).

```
npm install
npm run app
```

`npm run app:build` makes an installer in `src-tauri/target/release/bundle`: `nsis/*.exe` on Windows, `deb/*.deb` on Linux.

### Windows

Windows 10 or 11 with WebView2, which Windows 11 includes. Rust also needs the Visual Studio C++ build tools. The installer isn't signed, so Windows may ask before it runs.

### Lubuntu

Lubuntu 24.04 or newer, 64-bit. An old Chromebook is slow at building, so download the `.deb`, or build it on a faster Linux computer or in WSL. Then install it from its folder:

```
sudo apt install ./*amd64.deb
```

To build on Linux, first install Tauri's packages:

```
sudo apt install build-essential curl file libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

## Connect from Windows to Lubuntu

Follow [docs/APPS.md](docs/APPS.md). The same steps are in the app, under Apps.

## Your data

One file, `workstation.json`, in a folder shown under Settings:

- Windows: `%APPDATA%\local.claude.remote-workstation`
- Linux: `~/.local/share/local.claude.remote-workstation`

The previous save stays next to it as `workstation.backup.json`. `workstation.log` records what happened, without names, addresses or folders.

Don't write passwords in notes. The data file isn't encrypted.

## Keys

| Key | Does |
|---|---|
| Ctrl+1 to Ctrl+5 | Changes the page |
| / | Searches devices |
| Arrow keys, Esc | Moves through a menu, closes it |

## Development

```
npm test                                    # data rules and interface
cargo test --manifest-path src-tauri/Cargo.toml   # storage, launching, connection checks
npx tauri build --debug --no-bundle && npm run test:app   # the real app
```

`npm run dev` shows the interface alone in a browser, where nothing can be opened. [scripts/linux.sh](scripts/linux.sh) builds and tests in WSL.

More: [architecture](docs/ARCHITECTURE.md), [progress](docs/PROGRESS.md), [limitations](docs/LIMITATIONS.md), [design](docs/DESIGN.md), [plan](docs/PLAN.md), [workflow](docs/WORKFLOW.md).

## License

[MIT](LICENSE)
