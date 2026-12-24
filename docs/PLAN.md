# Implementation plan

Written 2026-12-23, after inspecting the environment. Progress is in [PROGRESS.md](PROGRESS.md).

## What was found

| Question | Answer |
|---|---|
| Project folder | Empty. No existing code, instructions or design system |
| Computer | Windows 11 Pro, WebView2 installed |
| Tools | Node 24, npm 11, Rust 1.100, Python 3.12, Git, VS Code, OpenSSH, Windows Terminal, Remote Desktop, WSL |
| Sorty, Jack | Found on the Desktop. Design documents, tokens and themes were read, nothing was changed |
| Mastergrid | Only a browser shortcut to a web app. No source or design documents on this computer |

## Decisions

1. **Tauri 2, React and TypeScript.** Sorty and Jack use the same stack. Tauri uses the web view already in the system, so it needs much less memory and disk space than Electron on an old Chromebook.
2. **Few dependencies.** React, Lucide icons and the Tauri API. Plain CSS with tokens; no animation or component library.
3. **One JSON file for data.** Small, readable and easy to back up. A database isn't needed for a few hundred records.
4. **The interface can't run arbitrary programs.** It sends a shortcut's ID. The Rust side reads the saved shortcut and starts it without a shell.
5. **Shortcuts aren't exported.** A profile file from elsewhere can therefore never add a program to launch.
6. **Solid surfaces by default on Linux.** Blur is expensive on old graphics hardware. It can be turned on in Settings.

## Milestones

1. Architecture and application shell
2. Device profiles, projects and saved data
3. Application shortcuts and hardware pages
4. Visual design, accessibility and responsive layout
5. Tests, fixes and documentation
