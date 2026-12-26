# Multitool

Hardware and network diagnostics for a Lubuntu Chromebook. It works without the main PC and without internet.

## Install

In the Workstation app: **Devices**, **Open**, **Files**, **Send files**, and choose `install-multitool.sh`. Then in **Terminal**:

```
bash install-multitool.sh
```

Open it on the Chromebook from the menu. It needs no password and changes nothing outside your home folder. The same command updates it. `bash install-multitool.sh remove` removes it and keeps your results.

## What each part does

| Part | Does | Uses |
|---|---|---|
| Dashboard | Processor, memory, storage, battery, temperature, failed services, devices without a driver | Linux's own files |
| Hardware | USB and PCI devices: working, driver not running, or no driver. What this computer can and can't do | The driver lists of the installed kernel |
| Wi-Fi | Networks nearby, channels, protection, advice for your own | NetworkManager's normal scan |
| Bluetooth | Devices that show themselves | bluetoothctl |
| Network | Interfaces, and a check from the cable to the internet | ip, ping |
| Discovery | Devices and 16 common services in an approved local network | Ordinary connections, 1 to 20 per second |
| Website | Certificate, encryption, headers, cookies, redirect of an approved site | openssl |
| Assessments | Who allowed what, where and when. Discovery and Website can't go beyond it | |
| Reports | Results with checksums, HTML reports, a log | |

Not included, on purpose: password guessing, disconnecting others, jamming, exploits, or anything hidden.

Not built yet: IP cameras, screenshots as evidence, and a link to the Workstation app beyond files.

## How it is built

`multitool/src` is one Rust program without dependencies on the system's libraries. It serves its interface to this computer's own browser at 127.0.0.1:47810. Every request needs a key that only your user can read, so other websites and computers get nothing. It closes itself five minutes after its window. The interface in `multitool/ui` shares the Workstation app's design.
