#!/usr/bin/env bash
# What `nix flake check` does, some names at a time: every check is built, every
# other package is evaluated. One process that evaluates all of it keeps every
# test host until it ends, and that is more memory than GitHub's runner has.
set -euo pipefail
system=x86_64-linux at_once=8

names() { nix eval --json ".#$1.$system" --apply builtins.attrNames | jq -r --arg of "$1" '.[] | ".#\($of).'$system'.\(.)"'; }

bad=0
names checks | xargs -n $at_once nix build --no-link --keep-going --no-update-lock-file --print-build-logs || bad=1
names packages | xargs -n $at_once nix path-info --derivation --no-update-lock-file || bad=1
nix eval --raw ".#formatter.$system.drvPath" >/dev/null || bad=1
nix eval --raw .#templates.config.path >/dev/null || bad=1
exit $bad
