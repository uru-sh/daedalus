#!/usr/bin/env bash
# platform/assets/apps-gone.sh, run as a switch runs it, over a folder of its
# own: of an app that is gone the cache and the image go, and never what is
# somebody's data or another app's.
set -euo pipefail
script=$1
root=$(mktemp -d)
trap 'rm -rf -- "$root"' EXIT
export ROOT=$root/home STATE_DIRECTORY=$root/state root
data=$ROOT/apps
export APPS=$root/apps HAS=$root/has USED=$root/used NETWORKS=$root/networks
KEPT=$root/kept
export APPS_USER=apps APPS_GROUP=apps APPS_HOME=/ APPS_RUN=/run
mkdir "$root/bin" "$root/state"

shim() { # the tool; what it does comes in
  { echo "#!$BASH" && cat; } >"$root/bin/$1"
  chmod +x "$root/bin/$1"
}
# The store of images: a file for each name, with its ID in it.
shim setpriv <<'E'
while [ "$1" != podman ]; do shift; done
shift
[ -z "${NO_PODMAN-}" ] || exit 125
at=$root/images/$(tr / _ <<<"${!#}")
case "$1 $2" in
  "image exists") [ -e "$at" ] ;;
  "image inspect") cat "$at" 2>/dev/null ;;
  "rmi --") ! grep -qx "$(cat "$at")" "$root/runs" && rm "$at" ;;
  "network ls") cat "$root/nets" ;;
  "network rm") ! grep -qx -- "${!#}" "$root/busy" && sed -i "/^${!#}\$/d" "$root/nets" ;;
  *) exit 99 ;;
esac
E
shim findmnt <<'E'
cat "$root/mounts"
E
export PATH=$root/bin:$PATH

fail() {
  echo "FAILED: $*" >&2
  exit 1
}
here() { for at in "$@"; do [ -e "$at" ] || fail "$at is not here"; done; }
gone() { for at in "$@"; do [ ! -e "$at" ] || fail "$at is still here"; done; }
rows() { printf '%s\n' "$@"; }

# Three apps, the first two with one image. `lamp` had an older one too.
begin() {
  rm -rf -- "$ROOT" "$root/images" "$root/state"
  mkdir -p {"$data","$ROOT/cache"}/{lamp,clock,desk}/seen "$root/images" "$root/state"
  for app in lamp clock desk; do echo "of $app" >"$data/$app/seen/data"; done
  echo one >"$root/images/x_shared"
  echo two >"$root/images/x_desk"
  echo three >"$root/images/x_old"
  : >"$root/runs"
  echo / >"$root/mounts"
  rows lamp clock desk >"$APPS"
  rows lamp$'\t'cache$'\t' lamp$'\t'image$'\t'x/old >"$HAS"
  run
  rows lamp$'\t'cache$'\t' lamp$'\t'image$'\t'x/shared clock$'\t'cache$'\t' \
    clock$'\t'image$'\t'x/shared desk$'\t'cache$'\t' desk$'\t'image$'\t'x/desk >"$HAS"
  rows "$data/lamp/seen" "$ROOT/cache/clock/seen" >"$USED"
  rows x/shared x/desk >"$KEPT"
}
run() { bash "$script" "$KEPT" 2>"$root/said"; }
leaves() { # an app: its folder is gone
  sed -i "/^$1\$/d" "$APPS"
  sed -i "/^$1\t/d" "$HAS"
  sed -i "/\/$1\//d" "$USED"
}

# The network of an app's parts goes with the app, once no container is on it;
# never one that is not of parts.
rows home-net parts-lamp-net >"$NETWORKS"
rows home-net parts-lamp-net parts-desk-net my-parts-net own-desk-net >"$root/nets"
echo parts-desk-net >"$root/busy"
: >"$USED" && : >"$KEPT"
begin
grep -qx parts-desk-net "$root/nets" || fail "a network somebody is on went"
: >"$root/busy"
run
rows home-net parts-lamp-net my-parts-net own-desk-net | cmp - "$root/nets" || fail "not the networks that stay"

begin
run
here "$ROOT"/cache/{lamp,clock,desk} "$root"/images/{x_shared,x_desk,x_old}

# The image is another app's too, the older one was its own.
leaves lamp
run
gone "$ROOT/cache/lamp" "$root/images/x_old"
here "$data"/{lamp,clock,desk}/seen/data "$ROOT"/cache/{clock,desk}/seen "$root"/images/{x_shared,x_desk}
! grep -q lamp "$root/state/has" || fail "it is still in the list"

# Podman is not there, or a container still has it: the next time.
leaves desk
echo x/shared >"$KEPT"
NO_PODMAN=1 run && fail "podman did not answer, and nobody was told"
gone "$ROOT/cache/desk"
here "$root/images/x_desk"
echo two >"$root/runs"
run
here "$root/images/x_desk"
: >"$root/runs"
run
gone "$root/images/x_desk"

# A cache inside what somebody keeps, or with that in it, is data.
begin
leaves lamp
echo "$ROOT/cache/lamp/seen/films" >>"$USED"
run
here "$ROOT/cache/lamp/seen"
grep -q "somebody uses" "$root/said" || fail "it does not say why"
begin
leaves lamp
echo "$ROOT" >>"$USED"
run
here "$ROOT/cache/lamp/seen"
begin
leaves lamp
rm -r "$ROOT/cache/lamp"
ln -s "$data/lamp" "$ROOT/cache/lamp"
run
here "$data/lamp/seen/data" "$ROOT/cache/lamp"
begin
leaves lamp
ln -s "$data/lamp" "$ROOT/cache/lamp/seen/link"
run
gone "$ROOT/cache/lamp"
here "$data/lamp/seen/data"
begin
leaves lamp
echo "$ROOT/cache/lamp/seen/usb" >"$root/mounts"
run
here "$ROOT/cache/lamp/seen"
