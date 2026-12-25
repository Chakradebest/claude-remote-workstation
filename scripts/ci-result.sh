#!/bin/bash
# Waits for a workflow on this branch's last commit and shows its result.
name="${1:-agent.yml}"; commit=$(git rev-parse HEAD)
for _ in $(seq 20); do id=$(gh run list --workflow "$name" --commit "$commit" --limit 1 --json databaseId -q '.[0].databaseId'); [ -n "$id" ] && break; sleep 3; done
gh run watch "$id" --exit-status --interval 10 >/dev/null 2>&1
echo "run $id: $(gh run view "$id" --json conclusion -q .conclusion)"
gh run view "$id" --log 2>/dev/null | cut -f3- | sed 's/^[^ ]*Z //' | grep -vE '^\s+(Compiling|Downloaded)|^##|^Get:|^Setting up|^Unpacking|^Selecting|^Preparing' | tail -"${2:-60}"
