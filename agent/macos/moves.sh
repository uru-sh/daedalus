#!/usr/bin/env bash
# Whether this release moves a computer to its new name (names/src/called.rs), and
# whether the Mac's app says the same: only with Uru.app in it can a Mac move, and
# with it in any other release a Mac would be asked for nothing it knows.
#
#   moves.sh on           1 or 0
#   moves.sh check <zip>  the app's zip has Uru.app, or has not, as the switch says
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"

on() {
  case "$(grep '^pub const ON: bool = ' "$here/../names/src/called.rs" || true)" in
    *' true;') echo 1 ;;
    *' false;') echo 0 ;;
    *) echo "$0: names/src/called.rs does not say whether this release moves a computer" >&2; return 1 ;;
  esac
}

check() {
  local on has list
  on="$(on)"
  list="$(unzip -Z1 "$1")"
  has="$(grep -cx 'Daedalus Agent.app/Contents/Helpers/Uru.app/Contents/MacOS/uru' <<< "$list" || true)"
  [ "$on" = "$has" ] || { echo "::error::the switch says $on, and $1 has $has programs called uru" >&2; return 1; }
}

case "${1-}" in
on | check) "$@" ;;
*) echo "usage: moves.sh on | check <zip>" >&2; exit 2 ;;
esac
