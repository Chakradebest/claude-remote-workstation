# Progress

Last updated 2026-12-25, version 0.2.0.

| Milestone | State |
|---|---|
| 1. Architecture and application shell | Done |
| 2. Device profiles, projects and saved data | Done |
| 3. Application shortcuts and hardware pages | Done |
| 4. Visual design, accessibility, responsive layout | Done, screen reader not tried |
| 5. Tests, fixes and documentation | Done, except the manual tests below |

## Version 0.2.0: connected devices

| Milestone | State |
|---|---|
| Hardware checks: Q1VZC "Parrot" with Ethernet, C720 "Peppy" with Wi-Fi, both Lubuntu 26.04 64-bit | Done |
| Encrypted link, pairing, discovery | Done |
| Agent and clickable installer | Done, not yet run on the Chromebooks |
| Files, terminal, monitoring, diagnostics, reconnecting | Done |
| Switching between a cable and Wi-Fi | Built. Only reconnecting on one network was tested |
| Both real Chromebooks | Next |
| Wi-Fi hosted by the main PC | Later |
| Fire TV Stick | After the first Chromebook connection works |

| Verified in 0.2.0 | How |
|---|---|
| Strangers, wrong codes, someone in between, repeated or changed packets are refused | Library tests, agent tests |
| Installing by launcher, no router, unplugging, firewall, crash, wrong clock, upgrade, uninstall | Ubuntu 26.04 at GitHub, with a simulated cable |
| Pairing, monitoring, a 60 MB file with the agent killed on the way, terminal through a break, app restart, impostor, unpairing | The real Windows app with a real agent in WSL |

## Verified

| What | How |
|---|---|
| Creating, editing and deleting devices | Interface tests |
| Saving across restarts | Interface tests, and the real app on Windows and Linux |
| Closing right after typing keeps the text | Real app on Windows |
| Export and import rules, refused files | Data tests and interface tests. The file windows themselves are under manual tests |
| Damaged data restores the backup | Interface tests, real app on both |
| Missing application is explained | Interface tests, real app on Windows |
| Shortcuts start real programs with exact options | Backend tests and real app on both |
| Project folder opens in an editor | Real app on Windows, with a stand-in editor |
| Connection checks | Backend tests on both, real app on Windows, against this computer |
| Keyboard | Interface tests; page keys, focus and opening a shortcut in the real app |
| Small screens | All 5 pages at 360 x 480, 800 x 600, 1024 x 600 and 1366 x 768 |
| Light and dark | The same pages, and contrast tests for all 12 theme variants |
| Log has no private details | Real app on both |

## Needs a manual test

- [ ] Set up both Chromebooks from the USB stick, and pair them
- [ ] Unplug the cable during a transfer and a terminal; sleep and wake
- [ ] Switch the Q1VZC between cable and Wi-Fi
- [ ] Install the app's `.deb` on a Chromebook, and see how fast it is
- [ ] Follow the Lubuntu steps in [APPS.md](APPS.md), then connect with SSH and Remote Desktop
- [ ] Check a real device on the network
- [ ] The Windows installer
- [ ] Export, Import and Browse windows
- [ ] Open a folder in VS Code, and Show folder
- [ ] PuTTY, RustDesk, AnyDesk, Remmina and QTerminal, which weren't started
- [ ] A screen reader, and a Windows contrast theme

## Next

1. Try both Chromebooks
2. Fire TV Stick: research, then a normal app that can be uninstalled
3. Start the Chromebook Universal Hardware Hub as its own project
