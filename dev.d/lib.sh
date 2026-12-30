# shellcheck shell=bash
# What the words of ./dev share. Sourced, with the root of the repository as the
# current folder. macOS brings bash 3.2: nothing newer is used here.
#
# DEV_CACHE     downloads and build output (default ~/.cache/daedalus-dev)
# DEV_JOBS      sets of steps side by side (default 2)
# DEV_MEMORY    a limit for each container, as 10g (default none)
# DEV_HOST_CONFIG  a checkout of a server's own configuration, to check its pages too

set -euo pipefail

die() {
  echo "$*" >&2
  exit 1
}

command -v jq >/dev/null || die "./dev needs jq (or nix, which brings it)"
export NIX_CONFIG="extra-experimental-features = nix-command flakes
${NIX_CONFIG:-}"

case "$(uname -s)" in
  Linux) os=linux ;;
  Darwin) os=mac ;;
  *)
    os=windows
    # Its jq ends lines as Windows does.
    jq() { command jq "$@" | tr -d '\r'; }
    ;;
esac

jobs="${DEV_JOBS:-2}"
cache="${DEV_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/daedalus-dev}"
# Each checkout builds in a folder of its own.
build="$cache/build/$(printf %s "$PWD" | cksum | cut -d' ' -f1)"
mkdir -p "$build/bin"
echo "$PWD" >"$build/checkout"
# The end-to-end scripts build there too: a folder two trees share can hold the other one's code.
export DEV_BUILD="$build"

# The output of a checkout that is gone goes too.
for of in "$cache"/build/*/checkout; do
  [ -d "$(cat "$of")" ] || rm -rf "${of%/checkout}"
done

# podman, or docker under its name for the scripts that call podman.
engine=podman
if ! command -v podman >/dev/null; then
  engine=docker
  if command -v docker >/dev/null; then ln -sf "$(command -v docker)" "$build/bin/podman"; fi
  PATH="$build/bin:$PATH"
fi

repo() { jq -r .repo agent/names/names.json; }

image() { # rust|node: the name holds what it is made from
  echo "localhost/daedalus-dev-$1:$(cat "dev.d/$1.Containerfile" dev.d/zig-cc.sh | cksum | cut -d' ' -f1)"
}

make_image() { # rust|node
  if ! "$engine" image inspect "$(image "$1")" >/dev/null 2>&1; then
    echo "making the $1 container, once"
    "$engine" build -q -t "$(image "$1")" -f "dev.d/$1.Containerfile" dev.d >/dev/null
  fi
}

contained() { # rust|node, set, command: run it in the container, from the root
  local more=(--security-opt label=disable)
  mkdir -p "$cache/$1" "$build/$2"
  # Rootless podman's root is you. Docker's is not.
  [ "$engine" = podman ] || more+=(--user "$(id -u):$(id -g)" -e HOME=/tmp)
  [ -z "${DEV_MEMORY:-}" ] || more+=(--memory "$DEV_MEMORY")
  if [ -n "${DEV_HOST_CONFIG:-}" ]; then
    more+=(-v "$DEV_HOST_CONFIG/modules:/host-modules:ro" -e PRIVATE_MODULES=/host-modules)
  fi
  # A tree beside the first one keeps its commits there.
  local git; git="$(realpath "$(git rev-parse --git-common-dir)")"
  [ "$git" = "$(realpath "$PWD")/.git" ] || more+=(-v "$git:$git:ro")
  "$engine" run --rm --init "${more[@]}" -v "$PWD:/w" -w /w -v "$cache/$1:/cache" -v "$build/$2:/build" \
    -e CARGO_BUILD_JOBS="$((($(nproc) + jobs - 1) / jobs))" "$(image "$1")" bash -euo pipefail -c "$3"
}

# Where a step runs: `rust` and `node` in their container on a Linux of yours, and with what is
# installed on GitHub, a Mac and Windows. `container` is the rust one everywhere.
where() { # needs
  case "$1" in
    container) echo rust ;;
    rust | node) if [ "$os" = linux ] && [ -z "${GITHUB_ACTIONS:-}" ]; then echo "$1"; else echo here; fi ;;
    *) echo here ;;
  esac
}

# Whether everything passed on these very files; `check all` runs only if nobody asked before.
# Leaves what it said in $said.
checked() {
  [ -z "$(git status --porcelain)" ] || die "commit first; these files are in no commit:
$(git status --short)"
  said="$build/checked/$(git rev-parse 'HEAD^{tree}')"
  passed_all || bash dev.d/check.sh all || true
  passed_all
}
passed_all() { grep -q '^\([1-9][0-9]*\) of \1 passed' "$said" 2>/dev/null; }
