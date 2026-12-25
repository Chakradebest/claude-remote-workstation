#!/bin/bash
# Tests the agent on Linux, from a temporary folder. Nothing is installed.
# On Windows, build first: cd agent; cargo test --no-run --target x86_64-unknown-linux-musl
# and cargo build --release with the same target. Then: wsl -d Ubuntu -- bash scripts/test-agent.sh
set -e
cd "$(dirname "$0")/../agent/target/x86_64-unknown-linux-musl"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
newest() { ls -t debug/build/workstation-agent/*/out/$1-* 2>/dev/null | grep -vE '\.(d|pdb|rlib|rmeta)$' | head -1; }
cp "$(newest workstation_agent)" "$work/unit"; cp "$(newest agent)" "$work/tests"; cp release/workstation-agent "$work/agent"
chmod +x "$work"/*; cd "$work"
./unit; AGENT_BIN="$work/agent" ./tests --nocapture
