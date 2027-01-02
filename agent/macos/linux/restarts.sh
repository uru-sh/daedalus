#!/usr/bin/env bash
# Starts the small Linux of a Mac more than once, and looks at what its apps kept.
#
#   restarts.sh keeps IMAGE            a file of an app is there after a restart
#   restarts.sh pinned LIST            the same of the image that the list names
#   restarts.sh moves V2 V3 IMAGE      what the published ones left comes to IMAGE
#
# IMAGE is a folder with `linux-arm64.tar.xz`; V2 and V3 those of `mac-linux-v2` and
# `-v3`. On Linux, with the disks, names and calls of helper.swift, which does not run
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

# up IMAGE before|now: the system disk as the helper before revision 5 made it, or as this one.
up() {
  local image="$work/$1" system root more=() id f said='' from=$SECONDS
  n=$((n + 1))
  if [ "$2" = before ]; then
    system="$work/system.img" root=LABEL=linux-system
  else
    system="$work/root.img" root=/dev/disk/by-id/virtio-system
    mkdir -p "$work/left"
    if [ -f "$work/system.img" ]; then
      id="$(stat -c %Y "$work/system.img")"
      while [ -e "$work/left/$id.img" ]; do id=$((id + 1)); done
      mv "$work/system.img" "$work/left/$id.img"
    fi
    rm -f "$work"/look-*
    for f in "$work"/left/*.img; do
      [ -e "$f" ] || continue
      id="left-$(basename "$f" .img)"
      cp --sparse=always "$f" "$work/look-$id.img"
      more+=(-drive "file=$work/look-$id.img,format=raw,if=none,id=$id" -device "virtio-blk-pci,drive=$id,serial=$id")
    done
  fi
  cp --sparse=always "$image/root.img" "$system"
  [ -f "$work/data.img" ] || truncate -s 16G "$work/data.img"
  qemu-system-aarch64 -M virt,gic-version=3 -cpu cortex-a76 -accel tcg,thread=multi -smp 4 -m 2048 \
    -display none -monitor none -kernel "$image/kernel" -initrd "$image/initrd" \
    -append "console=hvc0 root=$root rw quiet" \
    -drive "file=$system,format=raw,if=none,id=s" -device virtio-blk-pci,drive=s,serial=system \
    -drive "file=$work/data.img,format=raw,if=none,id=d,discard=unmap" -device virtio-blk-pci,drive=d,serial=data \
    "${more[@]}" -netdev user,id=n -device virtio-net-pci,netdev=n,romfile= -device virtio-rng-pci \
    -device "vhost-vsock-pci,guest-cid=$cid" -device virtio-serial-pci \
    -chardev "file,id=c,path=$work/console.log" -device virtconsole,chardev=c >"$work/qemu.log" 2>&1 &
  pid=$!
  while [ -z "$said" ]; do
    kill -0 "$pid" 2>/dev/null || fail "the machine ended: $(cat "$work/qemu.log")"
    [ $((SECONDS - from)) -lt 240 ] || fail "no answer: $(tail -n 20 "$work/console.log")"
    sleep 0.5
    said="$(call '"hello"' 5)"
  done
  jq -e .Ok.protocol <<<"$said" >/dev/null || fail "start $n of $1 says $said"
  ask '"setup"' >/dev/null
  echo "start $n: $1, after $((SECONDS - from)) s"
}
down() {
  call '"stop"' 4 >/dev/null
  for _ in $(seq 100); do kill -0 "$pid" 2>/dev/null || break; sleep 0.5; done
  cut_off
}
cut_off() { kill -9 "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; pid=''; }

disks() { find "$work/left" -name '*.img' -printf 'left-%f\n' | sed 's/\.img$//' | sort | jq -Rnc '[inputs]'; }
bring() { call "{\"bring\":{\"disks\":$(disks),\"room\":${1:-50000000000}}}" 300; }
# Whether the Linux has something at this path.
there() {
  case "$(call "{\"look\":\"$1\"}" 20)" in
    '{"Ok":"Nothing"}') return 1 ;;
    '{"Ok":'*) ;;
    *) fail "it did not say whether $1 is there" ;;
  esac
}

# Each disk has come this far, and what the Mac's agent does then.
steps() {
  local said
  said="$(bring)"
  [ "$(jq -r '[.Ok.disks[]] | unique | join(" ")' <<<"$said")" = "$1" ] || fail "not $1: $said"
  [ "$1" = copied ] || rm "$work"/left/*.img
}
# What is in the app's folder, all of it, in lines that can be compared.
all() { apps "cd $kept/$1; find . | sort | xargs -d '\n' stat -c '%n %F %a %u %g %h %s %Y'; find . -type f | sort | xargs -d '\n' sha256sum; find . -type l -printf '%p %l\n'"; }

keeps() {
  unpack "$1" image
  up image now
  apps "mkdir -p $kept/trial/data; echo kept > $kept/trial/data/file"
  down
  up image now
  [ "$(apps "cat $kept/trial/data/file 2>&1 || true")" = kept ] \
    || fail "what an app wrote is gone after a restart of this Linux"
  down
  echo "what an app wrote is there after a restart"
}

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

moves() {
  local was before=/var/lib/daedalus-apps/apps
  unpack "$1" v2; unpack "$2" v3; unpack "$3" image

  echo "— 0.5.3 kept an app on the disk that lasts; then 0.5.5 began it anew, and another one"
  up v2 before
  apps "mkdir -p $before/wiki/data; echo older > $before/wiki/data/page; chown 33:33 $before/wiki/data/page"
  down
  up v3 before
  apps "cd $kept; mkdir -p wiki/data notes/data; echo newer > wiki/data/page; cd notes/data
    echo text > one; chown 33:70 one; chmod 4750 one; ln one two; ln -s /nowhere link; mkfifo pipe
    touch -d '2026-12-28 10:00' one; dd if=/dev/urandom of=big bs=1M count=180 2>/dev/null; chown 999 big; chmod 1777 ."
  was="$(all notes)"
  down

  echo "— cut in the middle of the copy"
  up image now
  [[ "$(bring 1000)" = *'"Err":"no room: '* ]] || fail "it began without room"
  bring >/dev/null &
  until there "$base/brought/$(disks | jq -r '.[0]').new/notes/data/big"; do :; done
  ! there "$kept/notes" || fail "the copy was over before the cut"
  cut_off
  wait
  up image now
  ! there "$kept/notes" || fail "half a copy is in its place"
  steps copied
  steps copied
  down
  up image now
  steps checked
  [ "$(all notes)" = "$was" ] || fail "it is not the same: $(diff <(echo "$was") <(all notes))"
  [ "$(apps "cat $kept/wiki/data/page $base/beside/wiki/*/data/page" | xargs)" = "older newer" ] || fail "not both folders"
  apps "echo more > $kept/notes/data/later"
  down

  echo "— back to 0.5.5, which keeps this image: the app has all it had"
  up image before
  [ "$(apps "cat $kept/notes/data/later")" = more ] || fail "the app lost something on the way back"
  down
  echo "— and 0.5.5 with v3 all the same: the app begins empty, twice, and nothing of it is lost"
  up v3 before
  apps "ls $kept" | grep -q notes && fail "v3 has it?"
  apps "mkdir -p $kept/notes/data; echo third > $kept/notes/data/one"
  down
  cp --sparse=always "$work/system.img" "$work/again"

  echo "— forward again, two disks at once"
  up image now
  cut_off
  cp --sparse=always --preserve=timestamps "$work/again" "$work/system.img"
  up image now
  [ "$(disks | jq length)" = 2 ] || fail "a disk was written over: $(disks)"
  steps copied
  down
  up image now
  steps checked
  [ "$(apps "cat $kept/notes/data/later")" = more ] || fail "the app lost what it had"
  [ "$(apps "cat $base/beside/notes/*/data/one" | xargs)" = "third third" ] || fail "not every other folder is here"

  echo "— the other folder, and back"
  ask '{"other":"wiki"}' >/dev/null
  [ "$(apps "cat $kept/wiki/data/page")" = newer ] || fail "it has not the other folder"
  ask '{"other":"wiki"}' >/dev/null
  [ "$(apps "cat $kept/wiki/data/page")" = older ] || fail "it did not come back"
  ask '"ready"' >/dev/null
  down

  echo "— a disk nobody can mend: it stays, and no app is said to have nothing"
  mv "$work/again" "$work/system.img"
  dd if=/dev/zero of="$work/system.img" bs=1M seek=1 count=30 conv=notrunc status=none
  up image now
  was="$(bring)"
  [[ "$was" = *"is damaged"* ]] || fail "it was answered: $was"
  [ "$(disks | jq length)" = 1 ] || fail "the disk is gone"
  down
  echo "nothing was lost"
}

case "${1:-} $#" in
  "keeps 2" | "pinned 2" | "moves 4") "$@" ;;
  *) sed -n '2,13s/^# \{0,1\}//p' "$0"; exit 2 ;;
esac
