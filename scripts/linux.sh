#!/bin/bash
# Builds and tests the app inside a Linux made for testing (WSL). It never installs anything. From Windows:
#   wsl -d <name> -u root -- bash "/mnt/c/<path to project>/scripts/linux.sh" check|build|app|deb
set -eo pipefail
export PATH="$HOME/.cargo/bin:/usr/local/bin:$PATH" CARGO_TERM_COLOR=never
FROM="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p ~/claude-remote-workstation && cd ~/claude-remote-workstation
rsync -a --delete --exclude node_modules --exclude target --exclude dist --exclude gen --exclude test-output "$FROM"/ ./
[ node_modules/.package-lock.json -nt package-lock.json ] || { npm ci --no-audit --no-fund --silent; touch node_modules/.package-lock.json; }
case "$1" in
  check) cd src-tauri && cargo test 2>&1 | grep -E '^error|panicked|^test ' ;;
  build) npx tauri build --debug --no-bundle 2>&1 | grep -E '^error|-->|Built|Finished' ;;
  deb) npx tauri build --bundles deb 2>&1 | grep -E 'rror|Finished|\.deb' ; mkdir -p "$FROM/test-output"; cp src-tauri/target/release/bundle/deb/*.deb "$FROM/test-output/" ;;
  app) unset WAYLAND_DISPLAY; export GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1
    # A desktop that exists only in memory. WSL locks this folder, so it is opened first.
    mountpoint -q /tmp/.X11-unix && umount /tmp/.X11-unix; mkdir -p /tmp/.X11-unix && chmod 1777 /tmp/.X11-unix
    status=0; xvfb-run -a -s "-screen 0 1366x768x24" dbus-run-session -- bash -c "openbox >/dev/null 2>&1 & sleep 1; node scripts/test-app.mjs ${2:-debug}" || status=$?
    mkdir -p "$FROM/test-output"; cp test-output/*.png "$FROM/test-output/" 2>/dev/null || true; exit $status ;;
esac
