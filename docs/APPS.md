# Remote applications

The app opens programs you have installed. They do the connecting, and they ask for passwords.

## Prepare Lubuntu

Do this once, on the Lubuntu computer, in QTerminal.

1. For a remote terminal: `sudo apt install openssh-server`
2. For its desktop:
   ```
   sudo apt install xrdp
   echo startlxqt > ~/.xsession
   ```
3. Find its address with `hostname -I`. Use the first one.

Use these on your home network only. Don't forward their ports in your router. These steps are standard for Lubuntu but haven't been tried on your Chromebook yet.

## Connect from Windows

1. In **Devices**, choose **Add address** and enter the address. **Check** should then say Reachable. The port is 22 for SSH and 3389 for Remote Desktop.
2. In **Apps**, choose **Add shortcut** and start from **SSH terminal** or **Remote Desktop**. Pick the Lubuntu device.
3. If your Lubuntu user name differs from the Windows one, change the SSH option to `name@{host}`.
4. Sign out of the Lubuntu desktop before using Remote Desktop. One user can't usually run it twice.

## Starting points

| On | Name | Program | Options |
|---|---|---|---|
| Windows | Remote Desktop | `mstsc` | `/v:{host}` |
| Windows | SSH terminal | `wt` | `ssh`, `{host}` |
| Windows | PuTTY | `putty` | `-ssh`, `{host}` |
| Linux | Remmina | `remmina` | `-c`, `rdp://{host}` |
| Linux | SSH terminal | `qterminal` | `-e`, `ssh {host}` |
| Both | RustDesk | its own path | none |

Any other program works too. Write one option per line. Options that look like a password or token are refused.
