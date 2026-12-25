#!/bin/bash
# Makes the .deb and the USB folder from a built agent. Needs dpkg-deb: Linux or WSL.
#   agent/package/build.sh [folder for the results]
set -e
here="$(cd "$(dirname "$0")" && pwd)"; out="$(mkdir -p "${1:-$here/../../installers}" && cd "${1:-$here/../../installers}" && pwd)"
binary="$here/../target/x86_64-unknown-linux-musl/release/workstation-agent"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/../Cargo.toml" | head -1)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
root="$work/root"
put() { install -D -m "$1" "$2" "$root/$3"; sed -i 's/\r$//' "$root/$3"; }
install -D -m 755 "$binary" "$root/usr/bin/workstation-agent"
put 644 "$here/workstation-agent@.service" usr/lib/systemd/system/workstation-agent@.service
put 644 "$here/workstation-agent.desktop" usr/share/applications/workstation-agent.desktop
put 600 "$here/workstation-cable.nmconnection" usr/lib/NetworkManager/system-connections/workstation-cable.nmconnection
put 644 "$here/ranges" usr/share/workstation-agent/ranges
put 644 "$here/../../LICENSE" usr/share/doc/workstation-agent/copyright
for script in postinst prerm postrm; do put 755 "$here/$script" "DEBIAN/$script"; done
cat > "$root/DEBIAN/control" <<CONTROL
Package: workstation-agent
Version: $version
Architecture: amd64
Maintainer: Chakradebest <174377594+Chakradebest@users.noreply.github.com>
Installed-Size: $(du -sk "$root" | cut -f1)
Section: admin
Priority: optional
Homepage: https://github.com/Chakradebest/claude-remote-workstation
Description: Lets a paired computer look after this one
 Shows how this computer is doing, moves files and opens a terminal for a
 computer that was paired with a code shown here. Works over a direct cable
 or a local network, encrypted, without internet.
CONTROL
chmod 755 "$root/DEBIAN"
deb="workstation-agent_${version}_amd64.deb"
dpkg-deb --root-owner-group -Zxz --build "$root" "$work/$deb" >/dev/null
cp "$work/$deb" "$out/"

kit="$out/Chromebook setup"; mkdir -p "$kit/files"
rm -f "$kit"/files/*.deb
cp "$work/$deb" "$kit/files/"
for file in "Set up this Chromebook.desktop" HOW-TO.txt files/setup.sh; do sed 's/\r$//' "$here/kit/$file" > "$kit/$file"; done
chmod 755 "$kit/files/setup.sh" "$kit/Set up this Chromebook.desktop"
echo "$out/$deb"; echo "$kit"
