#!/usr/bin/env bash
# Around a test by hand with the apps of the installed Daedalus on this Mac.
#
#   by-hand.sh begin   before "Run apps" is turned on: refuses where apps hold
#                      data, or ever ran; notes the time
#   by-hand.sh end     deletes every app and all they kept, but only where all
#                      of that was made after a "begin" of the last two days
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
[ "$(uname)" = Darwin ] || { echo "This is not a Mac." >&2; exit 1; }
service="$(plutil -extract service raw "$here/../../names/names.json")"
dir="/Library/Application Support/$service"
# The disk with everything the apps keep.
data="$dir/linux/own/data.img"
agent="$dir/Daedalus Agent.app/Contents/MacOS/$service"
begun="$HOME/.$service-by-hand"

no() {
  echo "STOP: $*" >&2
  echo "Nothing was changed." >&2
  exit 1
}
sudo -v || no "this needs an administrator of this Mac."
sudo test -x "$agent" || no "Daedalus is not installed on this Mac."

case "${1:-}" in
  begin)
    if sudo test -e "$data"; then
      no "apps ran on this Mac and may hold data, and the end of this test deletes it. Use another Mac."
    fi
    date +%s >"$begun"
    echo "OK: no app holds data here. Begin."
    ;;
  end)
    [ -s "$begun" ] || no "this test was not begun here with: $0 begin"
    [ $(($(date +%s) - $(cat "$begun"))) -lt 172800 ] ||
      no "this test began more than two days ago: the apps may be in use by now."
    if sudo test -e "$data"; then
      made="$(sudo stat -f %B "$data")"
      [ "$made" -ge "$(cat "$begun")" ] || no "apps held data here before this test began."
    fi
    sudo "$agent" containers status
    printf 'Every app above goes, with all it kept. Type delete to go on: '
    read -r word
    [ "$word" = delete ] || no "you did not type delete."
    sudo "$agent" containers remove-all --sure
    rm "$begun"
    echo "OK: all of it is gone."
    ;;
  *)
    echo "usage: $0 begin|end" >&2
    exit 2
    ;;
esac
