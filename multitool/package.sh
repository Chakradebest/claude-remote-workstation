#!/bin/bash
# Makes install-multitool.sh, one file that contains the whole program.
#   multitool/package.sh [folder for the result]
set -e
here="$(cd "$(dirname "$0")" && pwd)"; out="${1:-$here/../installers}"; mkdir -p "$out"
binary="$here/target/x86_64-unknown-linux-musl/release/multitool"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/Cargo.toml" | head -1)
sum=$(sha256sum "$binary" | cut -d' ' -f1)
{
  sed -e 's/\r$//' -e "s/@VERSION@/$version/" -e "s/@SUM@/$sum/" "$here/install.sh"
  echo "__ICON__"; sed 's/\r$//' "$here/ui/icon.svg"
  echo "__PROGRAM__"; gzip -9nc "$binary" | base64 -w 76
} > "$out/install-multitool.sh"
ls -la "$out/install-multitool.sh"
