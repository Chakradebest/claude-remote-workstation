# Progress

Last updated 2026-12-23, version 0.1.0.

| Milestone | State |
|---|---|
| 1. Architecture and application shell | Done |
| 2. Device profiles, projects and saved data | Done |
| 3. Application shortcuts and hardware pages | Done |
| 4. Visual design, accessibility, responsive layout | Done, screen reader not tried |
| 5. Tests, fixes and documentation | Done, except the manual tests below |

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

- [ ] Install the `.deb` on the Lubuntu Chromebook, and see how fast it is
- [ ] Follow the Lubuntu steps in [APPS.md](APPS.md), then connect with SSH and Remote Desktop
- [ ] Check a real device on the network
- [ ] The Windows installer
- [ ] Export, Import and Browse windows
- [ ] Open a folder in VS Code, and Show folder
- [ ] PuTTY, RustDesk, AnyDesk, Remmina and QTerminal, which weren't started
- [ ] A screen reader, and a Windows contrast theme

## Next

1. Record the Chromebook's model, processor and RAM on the Hardware page
2. Start the Chromebook Universal Hardware Hub as its own project
