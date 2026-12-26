#!/bin/bash
# Tests the Multitool on Linux from a temporary folder: its own tests, then the real server.
set -e
cd "$(dirname "$0")/../multitool/target/x86_64-unknown-linux-musl"
work=$(mktemp -d); server=; trap 'kill $server 2>/dev/null || true; rm -rf "$work"' EXIT
unit=$(ls -t debug/build/multitool/*/out/multitool-* | grep -vE '\.(d|pdb)$' | head -1)
cp "$unit" "$work/unit"; cp release/multitool "$work/multitool"; chmod +x "$work"/*; cd "$work"
./unit 2>&1 | grep -vE '^test .* ok$|^$'
export HOME="$work/home" XDG_RUNTIME_DIR="$work" MULTITOOL_PORT=47999; mkdir "$HOME"
./multitool serve > address & server=$!; sleep 1
at=http://127.0.0.1:47999
status() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
expect() { [ "$2" = "$3" ] || { echo "FAILED $1: $2, not $3"; exit 1; }; echo "ok  $1"; }
expect "nothing without the key" "$(status $at/)$(status $at/api/overview)$(status "$at/open?key=wrong")" 403403403
curl -s -c jar "$(cat address)" -o /dev/null
expect "the key opens it" "$(status -b jar $at/api/overview)" 200
expect "another name for this computer is refused" "$(status -b jar -H 'Host: evil.example:47999' $at/api/overview)" 403
expect "another website is refused" "$(status -b jar -H 'Origin: https://evil.example' -H 'Content-Type: application/json' -d '{"kind":"network"}' $at/api/job)" 403
post() { curl -s -b jar -H 'Content-Type: application/json' -d "$2" $at/api/$1; }
get() { curl -s -b jar $at/api/$1; }
wait_job() { for _ in $(seq 240); do get job | grep -q '"state":"running"' || break; sleep 0.25; done; get job; }
expect "health and hardware answer" "$(status -b jar $at/api/health)$(status -b jar $at/api/hardware)" 200200
post job '{"kind":"website","target":"example.com"}' | grep -q 'Choose an assessment'; echo "ok  no active check without an assessment"
post assessments '{"name":"x"}' | grep -q '"authorization"'; echo "ok  an incomplete assessment is refused"
now=$(date +%s)
id=$(post assessments "{\"name\":\"Test\",\"owner\":\"Tester\",\"authorization\":\"Public example site\",\"targets\":[\"example.com\",\"127.0.0.0/30\"],\"methods\":[\"website\",\"inventory\"],\"starts\":$((now-10)),\"ends\":$((now+3600)),\"rate\":20,\"contact\":\"Tester\",\"stopConditions\":\"Any problem\",\"confirmed\":true}" | sed 's/.*"id":"\([0-9a-f]*\)".*/\1/')
post job "{\"kind\":\"website\",\"assessment\":\"$id\",\"target\":\"example.org\"}" | grep -q "approved targets"; echo "ok  a target that wasn't approved is refused"
post job "{\"kind\":\"website\",\"assessment\":\"$id\",\"target\":\"example.com\"}" > /dev/null; wait_job; echo
post job "{\"kind\":\"inventory\",\"assessment\":\"$id\",\"target\":\"127.0.0.0/30\"}" > /dev/null; sleep 0.5; post job '{"kind":"network"}' | grep -q 'Something else'; echo "ok  one job at a time"; wait_job; echo
post job '{"kind":"network"}' >/dev/null; wait_job; echo; get "records/$(get job | sed 's/.*"record":"\([0-9a-f]*\)".*/\1/')" | head -c 1500; echo
post job '{"kind":"wifi"}' >/dev/null; wait_job; echo; post job '{"kind":"bluetooth"}' >/dev/null; wait_job; echo
post report "{\"assessment\":\"$id\"}"; echo; report=$(ls "$HOME/Multitool reports/"*.html); grep -o '<h4>[^/]*</b>[^<]*' "$report" | head; grep -oE '<p>Certificate[^<]*' "$report"; grep -c 'matches' "$report"
get log | head -c 700; echo; ./multitool check | head -60
echo "All Multitool tests ran. Memory: $(awk '/VmRSS/{print $2}' /proc/$server/status) KB"
kill $server; server=
installer="$OLDPWD/../../../installers/install-multitool.sh"
if [ -f "$installer" ]; then
  bash "$installer"; bash "$installer" >/dev/null; [ -x "$HOME/.local/bin/multitool" ] && grep -q 'What it can do' "$HOME/Multitool check.txt" && grep -q '<svg' "$HOME/.local/share/icons/hicolor/scalable/apps/multitool.svg"; echo "ok  installs, and again over itself"
  if command -v desktop-file-validate >/dev/null; then desktop-file-validate "$HOME/.local/share/applications/multitool.desktop"; echo "ok  the menu entry is valid"; fi
  sed 's/^\(H4sI.\{20\}\)./\1x/' "$installer" > broken.sh; ! bash broken.sh; [ -x "$HOME/.local/bin/multitool" ]; echo "ok  a damaged file is refused, and the installed one stays"
  bash "$installer" remove; [ ! -e "$HOME/.local/bin/multitool" ] && [ -d "$HOME/.local/share/multitool" ]; echo "ok  removing it keeps the results"
fi
