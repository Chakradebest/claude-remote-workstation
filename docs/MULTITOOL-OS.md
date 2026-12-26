# Multitool OS

Lubuntu with a desktop of its own: it starts straight into the Multitool. The system underneath stays, because it brings the drivers, security updates and applications. Nothing is wiped.

## Upgrade

With the Workstation app: **Devices**, **Open**, **Files**, **Send files**, and choose `install-multitool-os.sh`. Then in **Terminal**:

```
bash install-multitool-os.sh
```

It asks for the Chromebook's password. Afterwards, log out or restart. The login screen offers **Multitool** first.

## Go back

- **Once:** choose Lubuntu under Session at the login screen.
- **For good:** `bash install-multitool-os.sh remove`. Your files and results stay.

## Use it

| | |
|---|---|
| Home button in the bar, or Super+D | Back to the Multitool |
| Super+T | Terminal |
| Super+E | Files |
| Super+Left, Super+Right | Window to one half |
| Alt+Tab | Next window |
| Power symbol on the home screen | Sleep, restart, shut down, log out |
| Wi-Fi, Look for networks, Join | Connect to a network, at 2.4 GHz, 5 GHz or whichever is better |
| Settings | Volume, brightness, date and time, light or dark, six themes |
| Routers | Opens RouterDeck. The first time, installs it from its GitHub release. Needs internet, or its `.deb` in the home folder |
| Saved Wi-Fi | Lists remembered networks, shows a password on request, and deletes a network with its password |
| Help | A step-by-step guide to everything, with search |
| Get Brave | Installs the browser from Brave's own package source. Needs internet |

## What is in it

| Part | From |
|---|---|
| Home screen, tools, settings | The Multitool, one Rust program of 1.6 MB |
| Its window | Firefox, with a profile of its own. Your own Firefox isn't changed |
| Windows, bar, network symbol, password prompts, files, terminal | Openbox and LXQt, which come with Lubuntu, in a theme made for this |
| Colours and shapes | Sorty's Fjord theme and design rules, and Jack's way of describing a theme |

Settings of this desktop are in `~/.config/multitool-os`. Applications started in it keep theirs there too, so they may look new the first time.

## Changes to the system

The package adds a session, a theme and the program. It makes the session the first choice at login and gives the login screen another background. Removing it undoes all of this. The test in `scripts/test-os.sh` checks that on Lubuntu 26.04.

## Wi-Fi on the Q1VZC

Its Atheros AR9462 is a Wi-Fi 4 (802.11n) card for 2.4 and 5 GHz, up to 300 Mbit/s. Software can't make it a Wi-Fi 5 card. "5G" on phones is something else and needs a modem and a SIM card.
