#!/bin/bash
# Installs the Multitool for this user only. No password, no internet, no changes to the system.
#   bash install-multitool.sh           install or update
#   bash install-multitool.sh remove    remove it; results and reports stay
file="$0"; version=@VERSION@; sum=@SUM@
bin="$HOME/.local/bin/multitool"; entry="$HOME/.local/share/applications/multitool.desktop"; icon="$HOME/.local/share/icons/hicolor/scalable/apps/multitool.svg"
stop() { echo "Can't continue: $1"; exit 1; }
[ "$(id -u)" != 0 ] || stop "start this as your normal user, without sudo."
if [ "$1" = remove ]; then
  pkill -x multitool 2>/dev/null; rm -f "$bin" "$entry" "$icon"
  echo "The Multitool is removed. Your results are still in ~/.local/share/multitool, and your reports in ~/Multitool reports."
  exit 0
fi
[ "$(uname -m)" = x86_64 ] || stop "this needs a 64-bit Intel or AMD system."
mkdir -p "$(dirname "$bin")" "$(dirname "$entry")" "$(dirname "$icon")" || stop "couldn't make its folders."
sed '1,/^__PROGRAM__$/d' "$file" | base64 -d 2>/dev/null | gzip -dc > "$bin.new" 2>/dev/null
[ "$(sha256sum "$bin.new" | cut -d' ' -f1)" = "$sum" ] || { rm -f "$bin.new"; stop "this file is damaged. Send it again."; }
chmod 755 "$bin.new"; pkill -x multitool 2>/dev/null; mv -f "$bin.new" "$bin" || stop "couldn't install the program."
sed -n '/^__ICON__$/,/^__PROGRAM__$/p' "$file" | sed '1d;$d' > "$icon"
cat > "$entry" <<ENTRY
[Desktop Entry]
Type=Application
Name=Multitool
Comment=Hardware and network diagnostics
Exec="$bin"
Icon=$icon
Categories=System;Utility;
ENTRY
"$bin" check > "$HOME/Multitool check.txt" 2>&1 || stop "the program doesn't run here: $(tail -1 "$HOME/Multitool check.txt")"
echo "Multitool $version is installed. Open it from the menu on this computer, under System Tools."
echo "What it found is in the file \"Multitool check.txt\" in your home folder."
exit 0
