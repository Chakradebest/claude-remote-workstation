# Progress

Last updated 2026-12-28. App and agent 0.2.0, HackOS (formerly Multitool OS) 0.4.1.

## Stage 1: the real equipment

| | ASUS SCAR 16 | Chromebook Q1VZC | Fire TV Stick |
|---|---|---|---|
| System | Windows 11 | Lubuntu 26.04, kernel 7.0, 64-bit | Fire OS 5, to be confirmed on the device |
| Processor, memory | Core Ultra 9 275HX, 32 GB, RTX 5080 | Celeron 1007U, 2 cores, 3.8 GB | To be read from the device |
| Storage | 464 GB free | 14.3 GB, 5.1 GB free | To be read |
| Ethernet | Realtek 2.5 Gbit | Broadcom BCM57785 Gigabit, driver tg3 | None |
| Wi-Fi | Intel BE200 | Atheros AR9462, driver ath9k, 2.4 and 5 GHz | Yes |
| Bluetooth | Yes | Foxconn 0489:e04e, driver btusb, working | To be read |

The C720 is left out for now.

**First real connection, 2026-12-26:** the app paired with the Q1VZC over a direct cable, without a router, and read its hardware. The cable runs at 100 Mbit/s although both ports can do 1000, so another cable may be faster.

## Multitool on the real Q1VZC, 2026-12-26

| | Result |
|---|---|
| Installing for one user, without a password | Works |
| Hardware | All 15 main devices found, each with a running driver, in 0.14 s |
| Wi-Fi | 20 networks on 2.4 and 5 GHz |
| Bluetooth | Adapter ready. The search ran 16 s and found nothing nearby |
| Connection check | Correct for a cable without a router. Noticed the 100 Mbit/s cable |
| Sensors | Four temperatures, 42 to 47 °C |
| Memory | 1.2 MB for the program, without the browser |

Noticed on this Chromebook: the battery reads 0% and isn't charging, and the clock is eight months behind. Assessments use the clock for their time window, so it has to be set first.

## Stages

| Stage | State |
|---|---|
| 1. Real equipment | ASUS and Q1VZC done. Fire TV waits for its approval |
| 2. Multitool foundation | Works on the real Q1VZC: see below. Its window hasn't been looked at there |
| 3. ASUS and Chromebook connection | Pairing, status, hardware and the terminal confirmed on the real cable. File transfer, unplugging and sleep still to try there |
| 4. Multitool modules | Wi-Fi, Bluetooth, discovery, website and reports built. Wi-Fi scan works on the Q1VZC. Bluetooth runs there, but no device was showing itself. Discovery and website not tried there. Cameras not started |
| 5. Fire TV redesign | Not started |
| 6. Software-only viewing | Test tool works on an emulator. Not tried on the Fire TV |
| HackOS, formerly Multitool OS | 0.2.0 runs on the real Q1VZC: session, bar, 63 applications, sound and brightness found, window 444 MB. 0.3.0 adds RouterDeck, Help, saved Wi-Fi, choice of band and a simpler file manager. It runs there too: 64 applications, both Wi-Fi bands found, saved passwords shown (one unexplained refusal shortly after login, then 44 of 44) and a made-up network deleted. Not tried there: joining at a chosen band. 0.4.0 runs there with its HackOS look: home screen ready 9 seconds after login, name lookups work, Brave, LocalSend and RouterDeck 1.2.0 installed, and 505 Ubuntu updates installed in 17 minutes. 0.4.1 is tested at GitHub only |
| 7. Integration | Later |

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

- [x] Set up the Q1VZC from the USB stick, and pair it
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
