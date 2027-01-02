#!/usr/bin/env bash
# Starts the small Linux of a Mac more than once, and looks at what its apps kept: a file
# is there after a restart, and after the disk grew; and a disk that looks empty and is not
# new is not written to.
#
#   restarts.sh keeps IMAGE      a folder with `linux-arm64.tar.xz`
#   restarts.sh pinned LIST      the same of the image that the list names
#
# On Linux, with the disks, names and calls of helper.swift, which does not run
# here: this is the Linux inside, never the program on the Mac. Needs qemu-system-aarch64
# (emulated where the computer is no arm64), socat, jq, and /dev/vhost-vsock to write to.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
base="$(sed -n 's/^pub const BASE: &str = "\(.*\)";/\1/p' "$here/../../src/node/containers/mod.rs")"
# What apps keep is in `apps` there.
kept=$base/apps
work="$(mktemp -d "${RESTARTS_IN:-/var/tmp}/restarts.XXXXXX")"
cid=$((7200 + RANDOM % 1000)) pid='' n=0
trap '[ -z "$pid" ] || kill -9 "$pid"; rm -rf "$work"' EXIT
fail() { echo "FAILED: $*" >&2; exit 1; }
for tool in qemu-system-aarch64 socat jq; do command -v "$tool" >/dev/null || fail "no $tool here"; done
[ -w /dev/vhost-vsock ] || fail "/dev/vhost-vsock cannot be written to (modprobe vhost_vsock)"

# A call as the Mac's agent makes it (calls.rs), given up after $2 seconds.
call() { printf '%s\n' "$1" | timeout "${2:-100}" socat -t 1 -,ignoreeof "VSOCK-CONNECT:$cid:1024" 2>/dev/null || true; }
# The same, and what it said; its error ends this.
ask() {
  local said
  said="$(call "$@")"
  jq -e 'has("Ok")' <<<"$said" >/dev/null || fail "$1 was answered: ${said:-nothing}"
  jq -r '.Ok' <<<"$said"
}
# A script as the apps' user, who is root in there.
apps() { ask "$(jq -cn --arg s "$1" '{podman: {args: ["unshare", "sh", "-euc", $s], env: null, limit: {secs: 90, nanos: 0}}}')"; }

unpack() { mkdir "$work/$2"; tar -C "$work/$2" -xJf "$1/linux-arm64.tar.xz"; }

# up [GB] [damaged]: as helper.swift starts it, with this much room for the apps.
up() {
  local image="$work/image" gb="${1:-16}" want="${2:-}" disk="$work/data.img" new='' said='' from=$SECONDS
  n=$((n + 1))
  [ -f "$disk" ] || { disk="$work/blank.img" new=' apps-disk=new'; rm -f "$disk"; }
  truncate -s ">${gb}G" "$disk"
  cp --sparse=always "$image/root.img" "$work/system.img"
  qemu-system-aarch64 -M virt,gic-version=3 -cpu cortex-a76 -accel tcg,thread=multi -smp 4 -m 2048 \
    -display none -monitor none -kernel "$image/kernel" -initrd "$image/initrd" \
    -append "console=hvc0 root=LABEL=linux-system rw quiet$new" \
    -drive "file=$work/system.img,format=raw,if=none,id=s" -device virtio-blk-pci,drive=s,serial=system \
    -drive "file=$disk,format=raw,if=none,id=d,discard=unmap" -device virtio-blk-pci,drive=d,serial=data \
    -netdev user,id=n -device virtio-net-pci,netdev=n,romfile= -device virtio-rng-pci \
    -device "vhost-vsock-pci,guest-cid=$cid" -device virtio-serial-pci \
    -chardev "file,id=c,path=$work/console.log" -device virtconsole,chardev=c >"$work/qemu.log" 2>&1 &
  pid=$!
  while [ -z "$said" ]; do
    kill -0 "$pid" 2>/dev/null || fail "the machine ended: $(cat "$work/qemu.log")"
    [ $((SECONDS - from)) -lt 240 ] || fail "no answer: $(tail -n 20 "$work/console.log")"
    sleep 0.5
    said="$(call '"hello"' 5)"
  done
  if [ "$want" = damaged ]; then
    [[ "$said" = *"cannot be read"* ]] || fail "a damaged disk, and it says $said"
    return 0
  fi
  jq -e .Ok.protocol <<<"$said" >/dev/null || fail "start $n says $said"
  [ -f "$work/data.img" ] || mv "$disk" "$work/data.img"
  ask '"setup"' >/dev/null
  echo "start $n: after $((SECONDS - from)) s"
}
down() {
  call '"stop"' 4 >/dev/null
  for _ in $(seq 100); do kill -0 "$pid" 2>/dev/null || break; sleep 0.5; done
  cut_off
}
cut_off() { kill -9 "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; pid=''; }

file() { apps "cat $kept/trial/data/file 2>&1 || true"; }
# The GB the apps have.
room() { apps "df -B1G --output=size $kept | tail -n 1"; }

keeps() {
  unpack "$1" image
  up
  apps "mkdir -p $kept/trial/data; echo kept > $kept/trial/data/file"
  down
  up 16
  [ "$(file)" = kept ] || fail "what an app wrote is gone after a restart of this Linux"
  down
  echo "what an app wrote is there after a restart"

  up 40
  for _ in $(seq 60); do [ "$(room)" -lt 36 ] || break; sleep 2; done
  [ "$(room)" -ge 36 ] || fail "the disk did not grow: $(room) GB"
  [ "$(file)" = kept ] || fail "what an app wrote is gone after the disk grew"
  down
  echo "the disk grew, and it is there"

  local was
  dd if="$work/data.img" of="$work/first" bs=1M count=1 status=none
  dd if=/dev/zero of="$work/data.img" bs=1M count=1 conv=notrunc status=none
  was="$(sum)"
  up 40 damaged
  down
  [ "$(sum)" = "$was" ] || fail "a damaged disk was written to"
  dd if="$work/first" of="$work/data.img" bs=1M conv=notrunc status=none
  up 40
  [ "$(file)" = kept ] || fail "what an app wrote is gone after the disk was mended"
  down
  echo "a disk without its first block was said to be damaged, and not written to"
}
# What is in the file, holes left out.
sum() { tar -C "$work" -cSf - --mtime=@0 data.img | sha256sum; }

pinned() {
  local url sha
  url="$(jq -er '.things["mac-linux"].from' "$1")"
  sha="$(jq -er '.things["mac-linux"].builds["mac-arm64"].digest | sub("^sha256:"; "")' "$1")"
  mkdir "$work/pinned"
  curl -fsSL --retry 3 -o "$work/pinned/linux-arm64.tar.xz" "$url"
  echo "$sha  $work/pinned/linux-arm64.tar.xz" | sha256sum -c --quiet
  echo "$url"
  keeps "$work/pinned"
}

case "${1:-} $#" in
  "keeps 2" | "pinned 2") "$@" ;;
  *) sed -n '2,13s/^# \{0,1\}//p' "$0"; exit 2 ;;
esac
