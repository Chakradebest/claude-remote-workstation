# Known limitations

- **Not tried on your hardware yet.** The Linux version ran on Ubuntu 24.04 in WSL, not on Lubuntu or the Chromebook. Speed and memory use there are unknown.
- **64-bit Intel and AMD only.** A Chromebook with an ARM or 32-bit processor needs its own build.
- **Memory on Linux.** About 535 MB across all its processes in the test, which counts shared memory more than once and used no graphics card. On a computer with 2 GB, close it when you don't need it.
- **A connection check tries one port.** "No answer" can also mean a firewall blocks it, or the device sleeps.
- **The app sees that a program started,** not whether it connected.
- **Password detection covers common forms only,** such as `/p:` and `--password`. It doesn't look at notes.
- **The data file isn't encrypted.** Anyone who can use your account on this computer can read it.
- **Data doesn't sync between computers.** Move profiles with export and import.
- **Folders belong to one computer.** A project's folder opens only where that path exists.
- **On Linux, glass is a blur.** It is off unless you choose it.
- **The installers aren't signed,** and there are no automatic updates.
- **Mastergrid's design wasn't available,** so only Sorty and Jack shaped this one.
