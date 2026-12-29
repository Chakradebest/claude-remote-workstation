#!/bin/bash
# Upgrades a throwaway Lubuntu 26.04 at GitHub, starts the real session on a screen in memory,
# uses it, takes pictures, and goes back.
[ "$GITHUB_ACTIONS" = true ] || { echo "Only for GitHub Actions."; exit 1; }
mkdir -p pictures; export DISPLAY=:7 XDG_RUNTIME_DIR=$(mktemp -d); chmod 700 "$XDG_RUNTIME_DIR"; failed=0
ok() { echo "ok  $1"; }; miss() { echo "FAILED $1"; failed=1; }
bad() { echo "FAILED $1"; import -window root pictures/failed.png; tail -40 "$XDG_RUNTIME_DIR/multitool-session.log"; exit 1; }
wait_for() { for _ in $(seq "$1"); do "${@:2}" >/dev/null 2>&1 && return 0; sleep 0.5; done; return 1; }
shot() { sleep "${2:-1}"; import -window root "pictures/$1.png"; }
cp installers/install-multitool-os.sh /tmp/u.sh; bash /tmp/u.sh || bad "upgrade"; dpkg -s multitool-os | grep -q 'Status: install ok' || bad "package"
desktop-file-validate /usr/share/applications/multitool*.desktop && ok "upgrades, and its menu entries are valid"
sudo grep -q multitool-session /var/lib/sddm/state.conf && ok "the login screen offers it first" || miss "login screen"
Xvfb :7 -screen 0 1366x768x24 >/dev/null 2>&1 & sleep 2
greeter=$(command -v sddm-greeter-qt6 || command -v sddm-greeter); timeout 9 "$greeter" --test-mode --theme /usr/share/sddm/themes/lubuntu >/tmp/greeter.txt 2>&1 & shot login 7; sleep 3
mkdir -p "$HOME/Pictures/Wallpapers" "$HOME/.local/share/multitool/own"; convert -size 1366x768 gradient:'#7fb6d6'-'#f3d9c4' "$HOME/Pictures/Wallpapers/test 1.jpg"
dbus-run-session -- /usr/bin/multitool-session & session=$!; shot starting-first 1.2
wait_for 80 xdotool search --onlyvisible --class '^multitool$' || bad "the Multitool window"
ok "the session starts and opens the Multitool"
sleep 1; shot starting 0
wait_for 90 [ -e "$XDG_RUNTIME_DIR/multitool-ready" ] && ok "the starting picture gives way: $(grep -o "home screen ready.*" "$XDG_RUNTIME_DIR/multitool-session.log")" || miss "the starting picture stays"; sleep 4
for name in openbox lxqt-panel nm-tray lxqt-policykit pcmanfm-qt multitool; do pgrep "^${name:0:14}" >/dev/null && echo "    running: $name" || miss "$name isn't running"; done
shot home 9
xdotool getwindowgeometry "$(xdotool search --onlyvisible --class '^multitool$' | tail -1)"
key=$(cat "$XDG_RUNTIME_DIR/multitool.key"); at=http://127.0.0.1:47810
post() { curl -s -b "multitool=$key" -H 'Content-Type: application/json' -d "$2" $at/api/$1; }
curl -s -b "multitool=$key" $at/api/apps > /tmp/apps.json; python3 -c 'import json; a=json.load(open("/tmp/apps.json"))["apps"]; print("    applications:", len(a), sorted({x["group"] for x in a}))'
began=$(date +%s%N); icons=0; for id in $(python3 -c 'import json; [print(x["id"]) for x in json.load(open("/tmp/apps.json"))["apps"]]'); do [ "$(curl -s -o /dev/null -w '%{http_code}' -b "multitool=$key" "$at/icon/$id")" = 200 ] && icons=$((icons+1)); done; echo "    with a picture: $icons, all in $((($(date +%s%N)-began)/1000000)) ms"
post apps/start '{"id":"qterminal"}'; wait_for 30 xdotool search --onlyvisible --class qterminal && ok "starts an application" || miss "starting an application"
shot terminal 2
post apps/start '{"id":"pcmanfm-qt"}'; shot files 4
multitool home; sleep 1.5; [ -z "$(xdotool search --onlyvisible --class qterminal)" ] && ok "Home puts the other windows away" || miss "home"
shot home-again
post apps/start '{"id":"../../bin/sh"}' | grep -q "isn't installed" && ok "only listed applications can be started" || miss "application IDs"
# The Wi-Fi password: saved by NetworkManager, and never on a command line.
if systemctl is-active --quiet NetworkManager; then
  sudo nmcli connection add type wifi con-name probe ssid probe wifi-sec.key-mgmt wpa-psk >/dev/null
  printf 'set wifi-sec.psk secret-pass phrase\nsave persistent\nquit\n' | sudo nmcli connection edit id probe >/dev/null
  [ "$(sudo nmcli -s -g 802-11-wireless-security.psk connection show probe)" = "secret-pass phrase" ] && ok "a Wi-Fi password goes in through a pipe, with spaces" || miss "Wi-Fi password: $(sudo nmcli -s -g 802-11-wireless-security.psk connection show probe)"
  id=$(sudo nmcli -g connection.uuid connection show probe); saved=$(curl -s -b "multitool=$key" $at/api/wifi/saved)
  echo "$saved" | grep -q '"name":"probe"' && ! echo "$saved" | grep -q 'secret-pass' && ok "lists saved networks without their passwords" || miss "saved networks: $saved"
  shown=$(post wifi/saved/$id/password '{}'); echo "    asking for the password as a user without a login screen: $(echo "$shown" | sed 's/secret-pass phrase/(shown)/')"
  other=$(sudo nmcli -g UUID,TYPE connection show | grep -v wireless | head -1 | cut -d: -f1); post wifi/saved/$other/delete '{}' | grep -q "isn't saved" && ok "other connections can't be deleted there" || miss "deleting another connection"
  for band in a bg ''; do sudo nmcli connection modify probe 802-11-wireless.band "$band" || miss "band $band"; [ "$(sudo nmcli -g 802-11-wireless.band connection show probe)" = "$band" ] || miss "band $band wasn't kept"; done; ok "the band can be set to 5 GHz, 2.4 GHz and automatic"
  sudo nmcli connection delete probe >/dev/null
fi
# Joining answers at once and reports afterwards, because the browser drops requests while the network changes.
began=$(date +%s%N); post wifi/join '{"name":"no such network","security":"WPA2","password":"not a real one"}' >/tmp/j.txt; took=$((($(date +%s%N)-began)/1000000)); second=$(post wifi/join '{"name":"another","security":"","password":""}')
for _ in $(seq 120); do state=$(curl -s -b "multitool=$key" $at/api/wifi/join); [[ $state == *busy* ]] || break; sleep 0.5; done
[ $took -lt 1500 ] && [[ $state == *'"bad"'* ]] && [[ $state != *"not a real one"* ]] && ok "joining a network reports how it went ($took ms, then: $state)" || miss "joining: $took ms, $(cat /tmp/j.txt), $state, $second"
# Brave and RouterDeck, each from its maker's own source.
offers() { curl -s -b "multitool=$key" $at/api/apps | python3 -c 'import json,sys; print(" ".join(json.load(sys.stdin)["offers"]))'; }
[ "$(offers)" = "brave routerdeck" ] && ok "offers Brave and RouterDeck" || miss "offers: $(offers)"
get=/usr/share/multitool-os/get-app
head -c 100000 /dev/urandom > "$HOME/RouterDeck-1.5.0-linux.deb"; echo | bash $get routerdeck 2>&1 | grep -q "isn't the expected one" && ok "refuses a wrong RouterDeck file" || miss "a wrong file"; rm "$HOME/RouterDeck-1.5.0-linux.deb"
echo | bash $get brave >/tmp/brave.txt 2>&1; command -v brave-browser >/dev/null && ok "installs Brave" || { miss "Brave"; tail -8 /tmp/brave.txt; }
echo | bash $get routerdeck >/tmp/routerdeck.txt 2>&1; [ -z "$(offers)" ] && ok "installs RouterDeck" || { miss "RouterDeck"; tail -12 /tmp/routerdeck.txt; ls /usr/share/applications | grep -i router; }
router=$(curl -s -b "multitool=$key" $at/api/apps | python3 -c 'import json,sys; print(next((a["id"] for a in json.load(sys.stdin)["apps"] if "router" in a["id"].lower()), ""))')
post apps/start "{\"id\":\"$router\"}"; echo; wait_for 60 xdotool search --onlyvisible --name RouterDeck && ok "RouterDeck opens ($router)" || miss "opening RouterDeck"
shot routerdeck 8; pkill -f -i routerdeck; sleep 1; multitool home; shot home-complete 11
# The library of applications, from its search to starting one and removing it.
ask() { post market/ask "$1" | python3 -c "import json,sys; d=json.load(sys.stdin); $2"; }
state() { curl -s -b "multitool=$key" $at/api/market | python3 -c "import json,sys; d=json.load(sys.stdin); $1"; }
[ "$(ask '{"query":"localsend"}' 'print(d["apps"][0]["id"])')" = org.localsend.localsend_app ] && ok "finds LocalSend at Flathub" || miss "searching: $(post market/ask '{"query":"localsend"}' | head -c 200)"
[ "$(curl -s -o /dev/null -w '%{http_code}' -b "multitool=$key" $at/shelf/flathub/org.localsend.localsend_app)" = 200 ] && ok "shows its picture" || miss "picture"
for group in "" game network audiovideo graphics office education development utility; do ask "{\"group\":\"$group\"}" 'assert len(d["apps"]) > 10' || miss "group $group"; done
ask '{"id":"org.localsend.localsend_app"}' 'print("    LocalSend:", d)'
post market/act '{"from":"flathub","id":"a.b.c; touch /tmp/x","action":"install"}' | grep -q "isn't known" && post market/act '{"from":"ubuntu","id":"openbox","action":"remove"}' | grep -q "isn't known" && ok "only applications from the lists are accepted" || miss "names"
for name in $(state 'print(*[a["id"] for a in d["ubuntu"] if a["id"] != "localsend"])'); do apt-cache policy $name | grep -q 'Candidate: [0-9]' || miss "Ubuntu doesn't have $name"; done
before=$(df --output=used -BM / | tail -1); echo | bash $get install flathub org.localsend.localsend_app >/tmp/flathub.txt 2>&1; [ "$(state 'print(d["flathub"][0]["name"])')" = LocalSend ] && ok "installs LocalSend (disk: $before before, $(df --output=used -BM / | tail -1) after)" || { miss "installing LocalSend"; tail -15 /tmp/flathub.txt; }
post market/act '{"from":"flathub","id":"org.localsend.localsend_app","action":"open"}'; wait_for 90 xdotool search --onlyvisible --name LocalSend && ok "LocalSend opens" || miss "opening LocalSend"
shot localsend 6; flatpak kill org.localsend.localsend_app; sleep 1
yes | bash $get install ubuntu mpv >/tmp/mpv.txt 2>&1; [ "$(state 'print([a["installed"] for a in d["ubuntu"] if a["id"]=="mpv"][0])')" = True ] && ok "installs mpv from Ubuntu" || { miss "mpv"; tail -8 /tmp/mpv.txt; }
curl -s -b "multitool=$key" -H 'Content-Type: application/json' -d '{"mode":"light","theme":"hackos","wallpaper":"test 1.jpg"}' $at/api/look; echo; echo | bash $get copy | sed 's/^/    /'; mkdir /tmp/kit; sed '1,/^__KIT__$/d' "$HOME/hackos-setup.sh" | tar -xJ -C /tmp/kit
grep -q mpv /tmp/kit/apt.txt && grep -q localsend /tmp/kit/flathub.txt && grep -q brave /tmp/kit/makers.txt && [ -f "/tmp/kit/wallpapers/test 1.jpg" ] && ! grep -rqF "$HOME" /tmp/kit/config && ok "makes a setup file with applications and look" || { miss "setup file"; ls -R /tmp/kit | head -40; }
echo "    applications from Ubuntu in it: $(wc -l < /tmp/kit/apt.txt), snaps: $(tr '\n' ',' < /tmp/kit/snap.txt)"
yes | bash $get install ubuntu localsend >/tmp/ls.txt 2>&1; [ "$(state 'print([a["installed"] for a in d["ubuntu"] if a["id"]=="localsend"][0])')" = True ] && ok "installs LocalSend's small package" || { miss "small LocalSend"; tail -8 /tmp/ls.txt; }
post market/act '{"from":"ubuntu","id":"localsend","action":"open"}'; wait_for 60 xdotool search --onlyvisible --name LocalSend && ok "it opens" || miss "opening the small LocalSend"; pkill -f -i localsend
yes n | bash $get updates >/tmp/updates.txt 2>&1; grep -q "  Done." /tmp/updates.txt && ok "looks for updates: $(grep '==' /tmp/updates.txt | tr -s ' =' ' ' | tr '\n' ';')" || { miss "updates"; tail -15 /tmp/updates.txt; }
# The self-repair, with the troubles made on purpose.
fix=/usr/share/multitool-os/repair; device=$(ip -j -4 route show default | python3 -c 'import json,sys; print(json.load(sys.stdin)[0]["dev"])')
systemctl is-active -q multitool-repair.timer && r=$(sudo $fix) && [[ $r == good* ]] && ok "a working connection is left alone: $r" || miss "repair: $r"
sudo resolvectl dns "$device" 192.0.2.1; sudo resolvectl domain "$device" '~.'; sudo resolvectl flush-caches; timeout 8 getent ahostsv4 ubuntu.com >/dev/null && echo "    (names still work with a dead name server)"
r=$(sudo $fix); getent ahostsv4 debian.org >/dev/null && [[ $r == good*"public name servers"* ]] && ok "a dead name server is replaced: $r" || miss "name servers: $r"; sudo resolvectl revert "$device"; sudo systemctl restart systemd-resolved; sleep 1
sudo systemctl stop chrony chronyd systemd-timesyncd 2>/dev/null; now=$(date +%s); sudo date -s '2026-04-20 10:00' >/dev/null; r=$(sudo $fix); late=$(( $(date +%s) - now )); [ $late -ge 0 ] && [ $late -lt 200 ] && ok "a clock that is months behind is corrected: $r" || { miss "clock: $r, off by $late"; sudo date -s "@$((now+30))" >/dev/null; }
# A spare router on the cable, without internet: it answers every name with "no address".
sudo ip link add spare0 type dummy; sudo ip addr add 192.0.2.10/24 dev spare0; sudo ip link set spare0 up; sudo ip route add default via 192.0.2.1 dev spare0 metric 9000
python3 -c 'import socket
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.bind(("192.0.2.10",5354))
while True:
    q,a=s.recvfrom(1500); s.sendto(q[:2]+b"\x81\x80"+q[4:6]+bytes(6)+q[12:],a)' & spare=$!
sudo resolvectl dns spare0 192.0.2.10:5354; sudo resolvectl default-route spare0 yes; sleep 1; wrong=$(resolvectl query --cache=no -4 -i spare0 debian.org 2>&1 | head -1); r=$(sudo $fix)
[[ $(resolvectl default-route spare0) == *no ]] && [[ $(resolvectl default-route "$device") != *no ]] && resolvectl query --cache=no -4 debian.org >/dev/null && [[ $r == good* ]] && ok "a spare router without internet isn't asked for names (it said: $wrong)" || miss "spare router: $r, $(resolvectl default-route spare0), $(resolvectl query --cache=no -4 debian.org 2>&1 | head -1)"
kill $spare; sudo ip link del spare0
python3 -c 'import http.server as h
class S(h.BaseHTTPRequestHandler):
    def do_GET(s): s.send_response(302); s.send_header("Location","http://login.invalid/"); s.end_headers()
    def log_message(s,*a): pass
h.HTTPServer(("127.0.0.1",8099),S).serve_forever()' & fake=$!; sleep 1; r=$(sudo MULTITOOL_CHECK=http://127.0.0.1:8099/ $fix); kill $fake; [[ $r == portal* ]] && ok "a network that wants a sign-in is recognized" || miss "sign-in page: $r"; sudo $fix >/dev/null
curl -s -b "multitool=$key" $at/api/network | grep -q '"repair":{' && ok "the home screen knows the result" || miss "the repair's result"
yes | bash $get remove ubuntu openbox 2>&1 | grep -q "It stays" && dpkg -s openbox >/dev/null && ok "never removes what the desktop needs" || miss "removing openbox"
yes | bash $get remove ubuntu mpv >/dev/null 2>&1; dpkg -s mpv 2>/dev/null | grep -q 'ok installed' && miss "removing mpv"
[ "$(curl -s -b "multitool=$key" $at/api/wallpapers)" = '["test 1.jpg"]' ] && [ "$(curl -s -o /dev/null -w '%{http_code}' -b "multitool=$key" "$at/wallpaper/test%201.jpg")" = 200 ] && [ "$(curl -s -o /dev/null -w '%{http_code}' -b "multitool=$key" "$at/wallpaper/..%2F..%2F.bashrc")" = 404 ] && ok "lists wallpapers, and only those" || miss "wallpapers"
# Every page, clicked in the real window.
multitool home; sleep 2; y=39; for page in home market dashboard hardware wifi saved bluetooth network inventory website assessments reports help; do case $page in dashboard|wifi|inventory|help) y=$((y+11)) ;; esac; xdotool mousemove 90 $y click 1; shot "page-$page" $([ $page = market ] && echo 9 || echo 1.5); y=$((y+38)); done
xdotool mousemove 90 688 click 1; shot page-settings 1.5
echo | bash $get remove flathub org.localsend.localsend_app >/tmp/out.txt 2>&1; [ "$(state 'print(len(d["flathub"]))')" = 0 ] && ok "removes LocalSend (disk: $(df --output=used -BM / | tail -1))" || { miss "removing LocalSend"; tail -8 /tmp/out.txt; }
echo "    memory in use: $(free -m | awk '/^Mem/{print $3}') MB; the Multitool: $(ps -o rss= -C multitool | awk '{s+=$1} END {print s/1024}') MB; its window: $(own=0; for p in $(pgrep -f firefox); do own=$((own + $(awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup 2>/dev/null || echo 0))); done; echo $((own/1024))) MB in $(pgrep -fc firefox) processes"
post control '{"set":"power","value":"leave"}'; wait_for 20 sh -c "! kill -0 $session" && ok "logging out ends the session" || miss "logging out"
sleep 1; pgrep -x multitool >/dev/null && miss "the Multitool is still running" || ok "nothing keeps running afterwards"
grep -vE '^$' "$XDG_RUNTIME_DIR/multitool-session.log" | sort | uniq -c | sort -rn | head -12
bash /tmp/u.sh remove >/dev/null; left=$(sudo find /usr /etc /run /var/lib/sddm -name '*multitool*' 2>/dev/null; sudo cat /usr/share/sddm/themes/lubuntu/theme.conf.user 2>/dev/null)
[ -z "$left" ] && ok "going back leaves nothing in the system" || miss "left: $left"
# As on another computer: everything of HackOS is gone, and the setup file brings it back.
rm -rf "$HOME/.local/share/multitool" "$HOME/Pictures/Wallpapers" "$HOME/.config/multitool-os"; sudo apt-get remove -yq brave-browser routerdeck >/dev/null 2>&1
bash "$HOME/hackos-setup.sh" >/tmp/setup.txt 2>&1 </dev/null; tail -8 /tmp/setup.txt
all=yes; part() { if "${@:2}" >/dev/null 2>&1; then echo "    there: $1"; else echo "    MISSING: $1"; all=no; fi; }
part HackOS command -v multitool-session; part Brave command -v brave-browser; part mpv command -v mpv; part LocalSend dpkg -s localsend; part RouterDeck dpkg -s routerdeck
part "LocalSend from Flathub" sh -c 'flatpak list --user --app | grep -i localsend'; part wallpaper test -f "$HOME/Pictures/Wallpapers/test 1.jpg"; part look grep 'test 1.jpg' "$HOME/.local/share/multitool/look.json"; part settings test -f "$HOME/.config/multitool-os/lxqt/panel.conf"; part "self-repair" systemctl is-active multitool-repair.timer
[ $all = yes ] && ok "the setup file makes a computer the same" || { miss "setup from the file"; tail -15 /tmp/setup.txt; }
echo "The session test ran to its end."; exit $failed
