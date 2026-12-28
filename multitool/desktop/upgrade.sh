#!/bin/bash
# Turns Lubuntu into HackOS: its own light desktop on top of the same system.
#   bash install-multitool-os.sh           upgrade, or update
#   bash install-multitool-os.sh remove    back to Lubuntu's own desktop
file="$0"; version=@VERSION@; sum=@SUM@
stop() { echo; echo "Can't continue: $1"; exit 1; }
[ "$(id -u)" != 0 ] || stop "start this as your normal user, without sudo. It asks for your password itself."
if [ "$1" = remove ]; then
  sudo dpkg --purge multitool-os && echo "Removed. At the next login you are back in Lubuntu's own desktop. Your files and results are still here."
  exit
fi
[ "$(dpkg --print-architecture 2>/dev/null)" = amd64 ] || stop "this needs a 64-bit Lubuntu."
missing=""; for program in openbox lxqt-panel lxqt-policykit-agent pcmanfm-qt qterminal nm-tray firefox; do command -v $program >/dev/null || missing="$missing $program"; done
[ -z "$missing" ] || stop "these parts of Lubuntu are missing:$missing"
[ "$(df --output=avail -k / | tail -1)" -gt 102400 ] || stop "there is less than 100 MB of free space."
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
sed '1,/^__PACKAGE__$/d' "$file" | base64 -d > "$work/multitool-os.deb" 2>/dev/null
[ "$(sha256sum "$work/multitool-os.deb" | cut -d' ' -f1)" = "$sum" ] || stop "this file is damaged. Send it again."
cat <<TEXT

  HackOS $version

  This adds a new desktop and makes it the first choice at the login screen.
  Lubuntu itself, your files, applications and settings stay as they are.
  To go back for one session, choose Lubuntu at the login screen.
  To go back for good:  bash install-multitool-os.sh remove

  Type this computer's password. Nothing shows while you type.

TEXT
# The system stops waiting for a password after some minutes. It is asked for again then.
for try in 1 2 3 4 5 6 7 8; do sudo -v && break; [ $try = 8 ] && stop "the password wasn't accepted. Nothing was changed."; echo; echo "  That took too long or wasn't right. Please type it again."; done
sudo dpkg -i "$work/multitool-os.deb" || stop "the package couldn't be installed. Undo it with: bash install-multitool-os.sh remove"
# The earlier copy for this user only would open instead of the new one.
rm -f "$HOME/.local/bin/multitool" "$HOME/.local/share/applications/multitool.desktop" "$HOME/.local/share/icons/hicolor/scalable/apps/multitool.svg"
# Kept for "Set up another computer".
mkdir -p "$HOME/.local/share/multitool" && cp "$file" "$HOME/.local/share/multitool/install.sh"
pkill -u "$(id -u)" -x multitool 2>/dev/null
echo; echo "  Done. Save your work, then log out or restart. The login screen offers HackOS first."
