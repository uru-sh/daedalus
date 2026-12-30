#!/usr/bin/env bash
# The packages apps and models need, put on and taken off by install.sh's own
# functions and os/linux/packages.rs, on containers of the systems it is for:
# with a person's own packages and settings, a broken system, a package that will
# not go, no network, somebody else at work, and the power cut, with what the
# person does after it (e2e-packages-inside.sh). What the
# service does with them is in e2e-install.sh, which takes far longer.
#
# Needs podman and the network. Prints PACKAGES_OK.
#
# Usage: agent/e2e-packages.sh [case…]   (default all)
#   E2E_CARGO, E2E_TARGET: cargo's home and target folders to use again
#   E2E_LOGS: a folder to keep what each case said
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
SYSTEMS="ubuntu:24.04 ubuntu:26.04 debian:13"
CASES="${*:-clean theirs settings broken fails bits32 offline words busy cut since used swap}"
cargo="${E2E_CARGO:-/tmp/agent-cargo}"
built="${E2E_TARGET:-${DEV_BUILD:-/tmp}/e2e-packages-target}"
work="$(mktemp -d)"
trap '[ -z "${E2E_LOGS:-}" ] || cp "$work"/*.log "$E2E_LOGS"/; podman unshare rm -rf "$work"' EXIT
mkdir -p "$cargo" "$built" "$work/w"

# Built on an older system than any of them, so it runs on all.
podman run --rm --memory=10g --cpus=5 -v "$root":/w:ro -v "$cargo":/cargo -v "$built":/t \
  -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/t -w /w/agent docker.io/library/rust:1.95.0-bookworm \
  cargo test -q --locked -p daedalus-agent --lib --no-run --message-format=json >"$work/built"
cp "$built/$(sed -n 's|.*"executable":"/t/\([^"]*\)".*|\1|p' "$work/built" | tail -n 1)" "$work/w/agent"
sed '/^case "$(uname -s)" in/,$d' "$root/agent/install.sh" >"$work/w/install.sh"
cp "$root/agent/e2e-packages-inside.sh" "$work/w/e2e-packages"

# one SYSTEM CASE: in a computer of its own, as root there.
one() {
  net=()
  [ "$2" != offline ] || net=(--network=none)
  kept="$work/${1/:/-}"
  if podman run --rm --memory=2g "${net[@]}" -v "$work/w":/w:ro -v "$kept":/kept \
    "docker.io/library/$1" bash /w/e2e-packages "$2" >"$kept.$2.log" 2>&1; then
    echo "ok      $1 $2"
  else
    echo "FAILED  $1 $2"
    tail -n 60 "$kept.$2.log" | sed 's/^/    /'
    return 1
  fi
}

# Fetched once for each system; then every case beside the others.
failed=0
for s in $SYSTEMS; do
  mkdir -p "$work/${s/:/-}"
  one "$s" fetch &
done
while [ -n "$(jobs -rp)" ]; do wait -n || failed=1; done
[ "$failed" = 0 ] || exit 1
for s in $SYSTEMS; do
  for c in $CASES; do
    while [ "$(jobs -rp | wc -l)" -ge 5 ]; do wait -n || failed=1; done
    one "$s" "$c" &
  done
done
for j in $(jobs -p); do wait "$j" || failed=1; done
[ "$failed" = 0 ] || exit 1
echo PACKAGES_OK
