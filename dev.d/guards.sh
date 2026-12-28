#!/usr/bin/env bash
# The rules about this repository itself that no other tool knows; each is a step.
set -euo pipefail
bad=0
wrong() {
  echo "$*" >&2
  bad=1
}
lines() { grep -nE "$1" /dev/null "${@:2}" || true; }

case "$1" in
  # Every script with a shell in its first line. What nix wraps has none, and is linted as it builds.
  shell)
    scripts() { git ls-files -- "$@" | while IFS= read -r f; do if head -n 1 "$f" | grep -qE '^#!.*[ /](ba)?sh( |$)'; then echo "$f"; fi; done; }
    lint="nix run --inputs-from . nixpkgs#shellcheck --"
    # shellcheck disable=SC2086
    scripts dev '*.sh' ':!nix' | xargs $lint dev.d/lib.sh dev.d/version.sh || bad=1
    # shellcheck disable=SC2086
    scripts 'nix/*.sh' | xargs $lint --severity=warning || bad=1
    ;;

  # GitHub and ./dev read one list: no step that GitHub skips, and no check that only GitHub has.
  steps)
    jq -r 'group_by(.name)[] | select(length > 1) | .[0].name' dev.d/steps.json | while read -r name; do echo "two steps are called $name" >&2; done
    jq -e 'group_by(.name) | all(length == 1)' dev.d/steps.json >/dev/null || bad=1
    # Otherwise the one that waits could keep the place that the other needs.
    jq -e '. as $all | all(.[] | select(.after); .after as $a | .set as $s | ([$all[] | .set] | index($s)) as $mine | any($all[:$mine][]; .name == $a))' dev.d/steps.json >/dev/null ||
      wrong "a step names an \"after\" that is not in a set above its own"
    called="$(grep -hoE '\./dev check [a-z -]+' .github/workflows/*.yml | sed 's/^\.\/dev check //' | tr ' ' '\n' | sort -u)"
    for set in $(jq -r '[.[].set] | unique[]' dev.d/steps.json); do
      grep -qx -- "$set" <<<"$called" || wrong "no workflow runs the set $set: add \`./dev check $set\` to one"
    done
    for name in $called; do
      jq -e --arg n "$name" 'any(.[]; .set == $n or .name == $n)' dev.d/steps.json >/dev/null || wrong "a workflow runs \`./dev check $name\`, which dev.d/steps.json does not have"
    done
    own="$(lines '(cargo (test|clippy|fmt|audit)|pnpm (exec|test|typecheck|lint|audit|build)|nix flake check|shellcheck -)' .github/workflows/*.yml | grep -vE ':[0-9]+: *#' || true)"
    [ -z "$own" ] || wrong "a check written in a workflow; make it a step of dev.d/steps.json:
$own"
    ;;

  # One release of Rust, wherever it is named.
  toolchains)
    want="$(sed -n 's/^channel = "\(.*\)"/\1/p' agent/rust-toolchain.toml)"
    for f in ios/core/rust-toolchain.toml session-host/rust-toolchain.toml; do
      grep -qx "channel = \"$want\"" "$f" || wrong "$f: not $want, as agent/rust-toolchain.toml says"
    done
    for f in agent/Cargo.toml session-host/Cargo.toml; do
      grep -qx "rust-version = \"${want%.*}\"" "$f" || wrong "$f: rust-version is not ${want%.*}"
    done
    grep -q "rust:$want-" dev.d/rust.Containerfile || wrong "dev.d/rust.Containerfile: not rust $want"
    ;;

  # A script that works in one person's folder alone.
  own-paths)
    found="$(git grep -nE '/tmp/phase6|/home/[a-z]+/projects' -- dev 'dev.d/*' '*.sh' '*.yml' '*.nix' ':!dev.d/guards.sh' || true)"
    [ -z "$found" ] || wrong "a path of one computer:
$found"
    ;;

  # Nix finds a download by its name and fingerprint alone. One made from a lock file whose name does
  # not change with that file is found in its old form, and a stale fingerprint is never noticed.
  fingerprints)
    # Go's name has the version in it, which the server's settings give with the fingerprint.
    for f in $(git grep -lE '(fetchPnpmDeps|fetchNpmDeps|npmDepsHash|fetchYarnDeps|yarnHash|fetchCargoVendor|cargoHash) ' -- '*.nix'); do
      grep -q 'lib/lock-name.nix' "$f" || wrong "$f: a download made from a lock file. Name it with nix/lib/lock-name.nix"
    done
    ;;

  advisories-rust)
    for lock in $(git ls-files '*Cargo.lock'); do
      echo "$lock"
      nix run --inputs-from . nixpkgs#cargo-audit -- audit --file "$lock" || bad=1
    done
    ;;

  *)
    echo "no rule is called $1" >&2
    exit 2
    ;;
esac
exit "$bad"
