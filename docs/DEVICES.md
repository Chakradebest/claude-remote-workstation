# Connected devices

For Lubuntu, Ubuntu or Debian on 64-bit Intel or AMD.

## Set up a device

1. Unpack `Chromebook-setup.zip` onto a USB stick.
2. On the device, open the folder and double-click **Set up this Chromebook**. If you are asked, choose **Execute**. If nothing happens, press F4 and type `bash files/setup.sh`.
3. Type the device's password. No internet is needed.
4. In the app, choose **Connect device** and type the code.

It installs a background service for your user, opens port 47800 in the firewall for local addresses only, and adds an Ethernet setting so that a cable works without a router. Nothing else changes.

## Cable or Wi-Fi

- **Cable:** plug it straight from one computer into the other. Any Ethernet cable works. No router or internet.
- **Wi-Fi:** both on the same network.
- With both, the cable is used, and Wi-Fi takes over when it is unplugged.

## If it doesn't connect

Open the device, then **Connection** and **Check connection**. It shows which step fails.

| It says | Do this |
|---|---|
| No cable or Wi-Fi | Check the plug, or join a network |
| The agent doesn't answer | Wake the device. On it, open **Workstation Agent** from the menu and choose **Status** |
| The device doesn't know this computer | Connect it again with a new code |

## On the device

**Workstation Agent** in the menu shows a new code, the status, and removes paired computers.

- **Update:** run a newer setup. Pairings stay.
- **Uninstall:** choose it in that menu, or `sudo dpkg --purge workstation-agent`. Your files stay.
- **If it doesn't start:** `systemctl status "workstation-agent@$USER"` tells why.
