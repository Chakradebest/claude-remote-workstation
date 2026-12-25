#!/bin/bash
# Checks this computer, installs the agent and shows a pairing code.
cd "$(dirname "$0")" || exit 1
finish() { echo; [ -t 0 ] && read -r -p "  Press Enter to close. "; exit "$1"; }
stop() { echo; echo "  Can't continue: $1"; echo "  Nothing was changed."; finish 1; }
ok() { echo "  ok   $1"; }

echo; echo "  Workstation Agent setup"; echo
[ "$(id -u)" != 0 ] || stop "start this as your normal user, not as root."
package=$(ls workstation-agent_*_amd64.deb 2>/dev/null | tail -1)
[ -n "$package" ] || stop "the installer file is missing. Copy the whole folder to the USB stick again."
[ "$(uname -m)" = x86_64 ] && [ "$(dpkg --print-architecture 2>/dev/null)" = amd64 ] || stop "this needs a 64-bit Intel or AMD system. This one is $(uname -m)."
ok "64-bit system"
. /etc/os-release
case "$ID $ID_LIKE" in *ubuntu*|*debian*) ;; *) stop "this needs Lubuntu, Ubuntu or Debian. This is $PRETTY_NAME." ;; esac
[ -d /run/systemd/system ] || stop "this system doesn't use systemd, which runs the agent."
ok "$PRETTY_NAME"
[ "$(df --output=avail -k / | tail -1)" -gt 51200 ] || stop "there is less than 50 MB of free space."
ok "enough space"
dpkg-deb --info "$package" >/dev/null 2>&1 || stop "the installer file is damaged. Copy the folder to the USB stick again."
new=$(dpkg-deb -f "$package" Version); old=$(dpkg-query -W -f '${Version}' workstation-agent 2>/dev/null)
if [ -n "$old" ] && dpkg --compare-versions "$old" gt "$new"; then stop "version $old is installed, which is newer than this one ($new)."; fi

echo; echo "  This installs version $new for the user $(id -un):"
echo "   - a service in the background, which starts with this computer"
echo "   - one open port, 47800, for your own network and cable only"
echo "   - an Ethernet setting, so that a cable works without a router"
[ -z "$old" ] || echo "  Version $old is replaced. Your pairings stay."
echo; echo "  Type your password when it asks."
command="WORKSTATION_USER=$(id -un) dpkg -i '$PWD/$package'"
if [ -n "$DISPLAY$WAYLAND_DISPLAY" ] && command -v pkexec >/dev/null; then
  pkexec sh -c "$command" >setup.log 2>&1; result=$?
  # 126 and 127: cancelled, or no window for the password.
  if [ $result = 127 ]; then sudo sh -c "$command" >setup.log 2>&1; result=$?; fi
else
  sudo sh -c "$command" >setup.log 2>&1; result=$?
fi
[ $result != 126 ] || stop "the password window was closed."
if [ $result != 0 ]; then echo; tail -8 setup.log | sed 's/^/  /'; echo; echo "  The installation didn't finish. To undo it: sudo dpkg --purge workstation-agent"; finish 1; fi
grep '^workstation-agent:' setup.log | sed 's/^/  /'
for _ in $(seq 20); do workstation-agent status >/dev/null 2>&1 && break; sleep 0.5; done
workstation-agent status >/dev/null 2>&1 || { echo; echo "  Installed, but it isn't running:"; systemctl status "workstation-agent@$(id -un)" --no-pager 2>&1 | tail -5 | sed 's/^/  /'; finish 1; }
ok "installed and running"
workstation-agent pair
finish $?
