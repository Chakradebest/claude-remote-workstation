#!/bin/bash
# Makes multitool-os_<version>_amd64.deb and install-multitool-os.sh. Needs dpkg-deb: Linux or WSL.
set -e
here="$(cd "$(dirname "$0")" && pwd)"; tool="$here/.."; out="${1:-$here/../../installers}"; mkdir -p "$out"; out="$(cd "$out" && pwd)"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$tool/Cargo.toml" | head -1)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT; root="$work/root"; share=usr/share/multitool-os
put() { install -D -m "$1" "$2" "$root/$3"; case $2 in *.png) ;; *) sed -i 's/\r$//' "$root/$3" ;; esac; }
install -D -m 755 "$tool/target/x86_64-unknown-linux-musl/release/multitool" "$root/usr/bin/multitool"
put 755 "$here/multitool-session" usr/bin/multitool-session
put 644 "$here/multitool-session.desktop" usr/share/xsessions/multitool-session.desktop
put 644 "$here/multitool.desktop" usr/share/applications/multitool.desktop
put 644 "$here/multitool-home.desktop" usr/share/applications/multitool-home.desktop
put 644 "$tool/ui/icon.svg" usr/share/icons/hicolor/scalable/apps/multitool.svg
for file in panel.conf lxqt.conf power.conf qterminal.ini files.conf openbox.xml background.png login.png splash.png; do put 644 "$here/$file" $share/$file; done
echo "$version" > "$root/$share/version"; chmod 644 "$root/$share/version"
for file in "$here"/icons/*.png; do put 644 "$file" $share/icons/"$(basename "$file")"; done
for file in "$here"/theme/*; do put 644 "$file" usr/share/lxqt/themes/multitool/"$(basename "$file")"; done
for file in "$here"/openbox/*; do put 644 "$file" usr/share/themes/Multitool/openbox-3/"$(basename "$file")"; done
put 644 "$tool/../LICENSE" usr/share/doc/multitool-os/copyright
put 755 "$here/get-app" $share/get-app; put 755 "$here/flathub" $share/flathub; put 644 "$here/setup.sh" $share/setup.sh; for unit in multitool-warm.service multitool-repair.service multitool-repair.timer; do put 644 "$here/$unit" usr/lib/systemd/system/$unit; done
put 755 "$here/repair" $share/repair; put 755 "$here/network-changed" usr/lib/NetworkManager/dispatcher.d/90-multitool; put 644 "$here/network.conf" usr/lib/NetworkManager/conf.d/90-multitool.conf
put 755 "$here/postinst" DEBIAN/postinst; put 755 "$here/postrm" DEBIAN/postrm
cat > "$root/DEBIAN/control" <<CONTROL
Package: multitool-os
Version: $version
Architecture: amd64
Maintainer: Chakradebest <174377594+Chakradebest@users.noreply.github.com>
Installed-Size: $(du -sk "$root" | cut -f1)
Depends: openbox, lxqt-panel, lxqt-policykit, pcmanfm-qt, qterminal
Section: x11
Priority: optional
Homepage: https://github.com/Chakradebest/claude-remote-workstation
Description: HackOS, a light desktop for hardware and network diagnostics
 HackOS as the whole desktop, on top of Lubuntu. Lubuntu's own session
 stays and can be chosen at the login screen.
CONTROL
chmod 755 "$root/DEBIAN"
deb="$work/multitool-os_${version}_amd64.deb"; dpkg-deb --root-owner-group -Zxz --build "$root" "$deb" >/dev/null; cp "$deb" "$out/"
{ sed -e 's/\r$//' -e "s/@VERSION@/$version/" -e "s/@SUM@/$(sha256sum "$deb" | cut -d' ' -f1)/" "$here/upgrade.sh"; echo "exit 0"; echo "__PACKAGE__"; base64 -w 76 "$deb"; } > "$out/install-multitool-os.sh"
ls -la "$out"/multitool-os_* "$out/install-multitool-os.sh"
