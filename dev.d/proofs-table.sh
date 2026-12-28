#!/usr/bin/env bash
# The table of nix/tests/README.md, from nix/tests/proofs.json. With `write` it is put there.
set -euo pipefail
readme=nix/tests/README.md
new="$(mktemp)"
trap 'rm -f "$new"' EXIT
{
  sed '/<!-- proofs -->/q' $readme
  jq -r '"", "| Proof | Shows | Again after | A release waits |", "|---|---|---|---|",
    (.[] | "| `\(.name)`\(if .byHand then ", by hand" else "" end) | \(.what) | \(.days) days | \(if .release then "yes" else "" end) |"), ""' nix/tests/proofs.json
  sed -n '/<!-- \/proofs -->/,$p' $readme
} >"$new"
if [ "${1:-}" = write ]; then
  cat "$new" >$readme
else
  diff $readme "$new" >&2 || { echo "$readme does not say what nix/tests/proofs.json says" >&2 && exit 1; }
fi
