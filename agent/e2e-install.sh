#!/usr/bin/env bash
# The installer on real clean systems: this tree as a release, signed with a
# throwaway key, put by install.sh on the images Ubuntu and Debian publish, in
# virtual machines beside a home (nix/tests/install-vm/).
#
# On each system: one line installs it and it joins the home; the line again
# changes nothing; an app of two parts keeps its rows over a restart; a model
# put there by the home answers the home, through the system's own firewall;
# an install the power cut anywhere is finished by the same line; a computer
# with too little, and one it is not for, is refused with nothing written; and
# with nix/tests/remove-vm in the tree, taking it off leaves what was there.
#
# Needs nix, podman, /dev/kvm, 10 GB of memory, 15 GB of disk in $TMPDIR and
# the network. Prints INSTALL_OK.
#
# Usage: agent/e2e-install.sh [ubuntu-24.04] [ubuntu-26.04] [debian-13]   (default all)
#   INSTALL_CASES: some of "whole cut small refused"
#   E2E_CARGO, E2E_TARGET: cargo's home and target folders to use again
#   E2E_AGENT: a static daedalus-agent of this tree, instead of building it
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
driver=""
# A driver that is stopped leaves its computers running: they are in $work.
clean() {
  cd /
  [ -z "$driver" ] || kill "$driver" 2>/dev/null || true
  for p in /proc/[0-9]*; do
    case "$(readlink "$p/cwd" 2>/dev/null)" in "$work"/*) kill "${p#/proc/}" 2>/dev/null || true ;; esac
  done
  rm -rf "$work"
}
trap clean EXIT
trap 'exit 1' INT TERM
if [ $# -eq 0 ]; then set -- ubuntu-24.04 ubuntu-26.04 debian-13; fi
target=x86_64-unknown-linux-musl

if [ -z "${E2E_AGENT:-}" ]; then
  cargo="${E2E_CARGO:-/tmp/agent-cargo}"
  built="${E2E_TARGET:-${DEV_BUILD:-/tmp}/e2e-install-target}"
  mkdir -p "$cargo" "$built"
  podman run --rm --memory=10g --cpus=5 -v "$root":/w:ro -v "$cargo":/cargo -v "$built":/t \
    -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/t -w /w/agent docker.io/library/rust:1.95.0-bookworm sh -c "
      apt-get -qq update >/dev/null && apt-get -qq install -y musl-tools >/dev/null &&
      rustup -q target add $target && cargo build --release --locked --target $target --bin daedalus-agent"
  E2E_AGENT="$built/$target/release/daedalus-agent"
fi

# The feed, as GitHub lays it out.
nix shell --inputs-from "$root" nixpkgs#openssl nixpkgs#jq -c bash -euo pipefail -s "$root" "$work" "$E2E_AGENT" "$target" <<'IN'
root="$1" work="$2" agent="$3" target="$4"
tag="agent-v$("$agent" version | cut -d' ' -f2)"
repo="$(jq -r .repo "$root/agent/names/names.json")"
dist="$work/feed/$repo/releases/download/$tag"
mkdir -p "$dist" "$work/feed/repos/$repo"
cp "$agent" "$dist/daedalus-agent-$target"
openssl genpkey -algorithm ed25519 -out "$work/key.pem"
bash "$root/agent/release.sh" manifest "$dist" "$tag" "$target"
bash "$root/agent/release.sh" sign "$dist" "$work/key.pem"
printf '[{"tag_name": "%s", "draft": false, "prerelease": false}]\n' "$tag" >"$work/feed/repos/$repo/releases"
public="$(openssl pkey -in "$work/key.pem" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')"
# The same installer, but for where a release is and whose it is.
at=http://192.168.1.1:8000
sed -e "s#^RELEASE_KEY=.*#RELEASE_KEY=\"$public\"#" -e "s#https://api\.github\.com/#$at/#" \
  -e "s#https://github\.com/#$at/#g" "$root/agent/install.sh" >"$work/feed/install.sh"
[ "$(diff "$root/agent/install.sh" "$work/feed/install.sh" | grep -c '^>')" = 6 ] ||
  { echo "install.sh asks for a release in another way now: see e2e-install.sh" >&2; exit 1; }
IN

nix build --out-link "$work/driver" "$root#vmtest-install"
mkdir "$work/run"
cd "$work/run"
INSTALL_FEED="$work/feed" INSTALL_SYSTEMS="$*" INSTALL_CASES="${INSTALL_CASES:-whole cut small refused}" \
  PYTHONUNBUFFERED=1 XDG_RUNTIME_DIR="$work/run" TMPDIR="$work/run" "$work/driver/bin/nixos-test-driver" -o "$work/run" &
driver=$!
wait "$driver"
echo INSTALL_OK
