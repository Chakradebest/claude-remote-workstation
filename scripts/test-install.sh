#!/bin/bash
# Installs, uses, upgrades and removes the agent on a throwaway Ubuntu with systemd. It changes
# the firewall, network and clock, so it refuses to run anywhere but on GitHub's machines.
[ "$GITHUB_ACTIONS" = true ] || { echo "Only for GitHub Actions."; exit 1; }
set -eE; trap 'echo "FAILED at line $LINENO"; sudo journalctl -u "workstation-agent@*" -n 20 --no-pager; sudo nmcli device; sudo nmcli connection; sudo journalctl -u NetworkManager -n 40 --no-pager; ip -br address; sudo ufw status' ERR
kit=$(realpath "installers/Chromebook setup"); cable=$(realpath link/target/debug/examples/cable); me=$(id -un)
passed() { echo "ok  $1"; }
until_ok() { for _ in $(seq "$1"); do "${@:2}" >/tmp/last 2>&1 && return 0; sleep 1; done; cat /tmp/last; return 1; }
pc() { sudo ip netns exec pc "$cable" "$number" /tmp/pc.key "$@"; }
address() { ip -6 -br address show cable0 | grep -q 'fe80::'; }

# A cable between "the Chromebook" (this machine) and "the PC". No router, no DHCP.
sudo ufw --force enable >/dev/null
sudo ip netns add pc; sudo ip link add cable0 type veth peer name eth0 netns pc
sudo ip netns exec pc ip link set lo up; sudo ip netns exec pc ip link set eth0 up
number=$(sudo ip netns exec pc cat /sys/class/net/eth0/ifindex)
sudo nmcli device set cable0 managed yes; sudo ip link set cable0 up

# The launcher, as the file manager starts it, from a folder with a space in its name.
mkdir -p "/tmp/USB DISK" /tmp/bin; cp -r "$kit/." "/tmp/USB DISK/"
printf '#!/bin/sh\nshift\nexec sh -c "$*" </dev/null >/tmp/window 2>&1\n' > /tmp/bin/qterminal; chmod +x /tmp/bin/qterminal
(cd / && env -u DISPLAY PATH="/tmp/bin:$PATH" gio launch "/tmp/USB DISK/Set up this Chromebook.desktop") || true
until_ok 60 grep -q 'Pairing code' /tmp/window; cat /tmp/window
passed "double-clicking the launcher installs it and shows a code"
systemctl is-active --quiet "workstation-agent@$me"; systemctl is-enabled --quiet "workstation-agent@$me"
[ "$(ps -o user= -C workstation-agent | sort -u | tr -d ' ')" = "$me" ]
passed "the service runs as $me, not as root"

until_ok 20 address
until_ok 10 pc find; cat /tmp/last
code=$(grep 'Pairing code' /tmp/window | tr -dc 0-9)
pc pair "$code"; until_ok 5 grep -q 'Paired with Test PC' /tmp/window; pc check
passed "found and paired over the cable, through the firewall"
sleep 50; address; pc check
passed "the cable still works after the usual wait for a router has passed"
sudo ip link set cable0 down; sleep 3; if pc find 2>/dev/null; then false; fi; sudo ip link set cable0 up
until_ok 20 pc check
passed "works again after the cable was unplugged"

sudo ip netns exec pc ip address add 203.0.113.2/24 dev eth0; sudo ip address add 203.0.113.1/24 dev cable0
if sudo ip netns exec pc timeout 3 bash -c 'echo > /dev/tcp/203.0.113.1/47800' 2>/dev/null; then false; fi
passed "the firewall refuses addresses that aren't local"

sudo kill -9 "$(pgrep -x workstation-age | head -1)"; until_ok 15 pc check
passed "comes back after a crash"
sudo timedatectl set-ntp false 2>/dev/null || true
real=$(date +%s); sudo date -s '2020-01-01' >/dev/null; result=0; pc check || result=1; sudo date -s "@$((real + 5))" >/dev/null; [ $result = 0 ]
passed "a wrong clock doesn't matter"
[ "$(busctl call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager CanReboot)" = 's "yes"' ]
passed "may restart the computer when asked"

before=$(sudo sha256sum /var/lib/workstation-agent/key)
sudo dpkg -i "$kit"/files/*.deb >/dev/null; until_ok 10 pc check
[ "$before" = "$(sudo sha256sum /var/lib/workstation-agent/key)" ]
passed "an upgrade keeps the key and pairing"

sudo dpkg --purge workstation-agent >/dev/null
left=$(pgrep -x workstation-age || true)
left+=$(sudo ufw status | grep 'Workstation Agent' || true)
left+=$(sudo find / -xdev \( -name '*workstation-agent*' -o -name 'workstation-cable*' \) -not -path '/proc/*' -not -path '/home/*' -not -path '/tmp/*' -not -path '/var/log/*' 2>/dev/null || true)
left+=$(nmcli -g NAME connection | grep 'Workstation cable' || true)
[ -z "$left" ] || { echo "left behind: $left"; false; }
passed "uninstalling leaves nothing behind"
echo "All installer tests passed."
