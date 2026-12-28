#!/bin/bash
# Turns a Lubuntu computer into the same HackOS as the one this file was made on.
#   bash hackos-setup.sh
# Inside: HackOS, its look and settings, wallpapers, and the list of applications, which are
# downloaded from their makers. No passwords, Wi-Fi networks or personal files.
stop() { echo; echo "  Can't continue: $1"; echo; exit 1; }
[ "$(id -u)" != 0 ] || stop "start this as your normal user, without sudo. It asks for your password itself."
[ "$(dpkg --print-architecture 2>/dev/null)" = amd64 ] || stop "this needs a 64-bit Lubuntu."
command -v lxqt-panel >/dev/null || stop "this needs Lubuntu."
kit=$(mktemp -d); alive=""; trap 'rm -rf "$kit"; [ -z "$alive" ] || kill $alive 2>/dev/null' EXIT
sed '1,/^__KIT__$/d' "$0" | tar -xJ -C "$kit" 2>/dev/null || stop "this file is damaged. Copy it again."
missed=(); part() { echo; echo "  == $1"; echo; }
echo; echo "  HackOS setup"; echo
echo "  Free space: $(df -h --output=avail "$HOME" | tail -1 | tr -d ' '). The password is asked once. Nothing shows while you type."
echo
for try in 1 2 3 4 5 6 7 8; do sudo -v && break; [ $try = 8 ] && stop "the password wasn't accepted. Nothing was changed."; echo "  Please type it again."; done
( while sleep 50; do sudo -n -v 2>/dev/null || exit; done ) & alive=$!

part "HackOS"
bash "$kit/install.sh" </dev/null || stop "HackOS couldn't be installed. See the messages above."
mkdir -p "$HOME/.local/share/multitool" "$HOME/Pictures/Wallpapers" "$HOME/.local/share/fonts" "$HOME/.config/multitool-os"
[ -d "$kit/own" ] && cp -r "$kit/own" "$HOME/.local/share/multitool/"
if [ -f "$kit/own/login.jpg" ]; then
  sudo install -D -m 644 "$kit/own/login.jpg" /usr/share/multitool-os/own/login.jpg
  theme=/usr/share/sddm/themes/lubuntu; [ -d $theme ] && printf '# From multitool-os. Removed with it.\n[General]\nbackground=/usr/share/multitool-os/own/login.jpg\n' | sudo tee $theme/theme.conf.user >/dev/null
fi
[ -d "$kit/wallpapers" ] && cp -r "$kit/wallpapers/." "$HOME/Pictures/Wallpapers/"
[ -d "$kit/fonts" ] && cp -r "$kit/fonts/." "$HOME/.local/share/fonts/" && fc-cache -f 2>/dev/null
[ -f "$kit/look.json" ] && cp "$kit/look.json" "$HOME/.local/share/multitool/look.json"
if [ -d "$kit/config" ]; then grep -rlF '@HOME@' "$kit/config" | while read -r file; do sed -i "s|@HOME@|$HOME|g" "$file"; done; cp -r "$kit/config/." "$HOME/.config/multitool-os/"; fi
[ -s "$kit/zone" ] && sudo timedatectl set-timezone "$(cat "$kit/zone")" 2>/dev/null

# HackOS is there now, and with it the repair of the clock and of name servers that don't answer.
sudo /usr/share/multitool-os/repair >/dev/null 2>&1; offline=""
timeout 15 bash -c 'echo > /dev/tcp/archive.ubuntu.com/80' 2>/dev/null || { offline=yes; missed+=("the applications, because there is no internet. Join a network and run this file again"); }
if [ -z "$offline" ]; then
  get=/usr/share/multitool-os/get-app
  have() { dpkg-query -W -f='${db:Status-Status}' "$1" 2>/dev/null | grep -qx installed; }
  part "Applications from Ubuntu"
  sudo apt-get update -q || missed+=("the list of Ubuntu's applications")
  new=(); while read -r name; do have "$name" && continue; if apt-cache policy "$name" 2>/dev/null | grep -q 'Candidate: [0-9]'; then new+=("$name"); else missed+=("$name"); fi; done < <(cat "$kit/apt.txt" 2>/dev/null)
  if [ ${#new[@]} -gt 0 ]; then
    echo "  ${new[*]}"
    # Together is faster. If one of them fails, the others still come.
    sudo DEBIAN_FRONTEND=noninteractive apt-get install -y "${new[@]}" </dev/null || for name in "${new[@]}"; do sudo DEBIAN_FRONTEND=noninteractive apt-get install -y "$name" </dev/null || missed+=("$name"); done
  else echo "  Nothing to add."; fi
  while read -r name; do part "$name"; bash $get $name </dev/null || missed+=("$name"); done < <(cat "$kit/makers.txt" 2>/dev/null)
  while read -r name; do part "$name"; bash $get install flathub "$name" </dev/null || missed+=("$name"); done < <(cat "$kit/flathub.txt" 2>/dev/null)
  while read -r name way; do snap list "$name" >/dev/null 2>&1 && continue; part "$name"; sudo snap install "$name" $way </dev/null || missed+=("$name"); done < <(cat "$kit/snap.txt" 2>/dev/null)
fi
echo; echo "  ------------------------------------------------------------"
echo "  Done. Restart this computer, and HackOS starts."
[ ${#missed[@]} = 0 ] || { echo; echo "  These couldn't be added. You can try them again in Get apps:"; printf '    %s\n' "${missed[@]}"; }
echo; exit 0
__KIT__
