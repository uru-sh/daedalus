#!/bin/bash
# Beside the move, on the computer it happens on: what may never be is written
# down the moment it is, and once all is at rest the computer is stopped.
#   judge.sh HOW-MANY-CONTAINERS | who
export PATH=/usr/sbin:/usr/bin:/sbin:/bin
apps=$1 broken=/var/test/broken

bad() {
  echo "$*" >>/var/test/bad
  sync
}

# A service that works has more of the data open than the lock it asks for.
works() {
  local pid
  pid=$(systemctl show -p MainPID --value "$1.service" 2>/dev/null)
  [ "${pid:-0}" != 0 ] || return 1
  find "/proc/$pid/fd" -lname '/var/lib/*' -printf '%l\n' 2>/dev/null |
    grep -E '^/var/lib/(daedalus-agent|uru)/' | grep -qv 'agent\.lock'
}

# Which of the two works, for test.py.
if [ "$1" = who ]; then
  works daedalus-agent && echo old
  works uru && echo new
  exit 0
fi

well() {
  timeout 10 "$1" status >/dev/null 2>&1 &&
    timeout 20 "$1" containers status 2>/dev/null | grep -qE '"running": *true'
}

rests() {
  if [ -e $broken ]; then
    # A cut in the last try counts it twice.
    grep -q '"gone"' /opt/uru/move.json 2>/dev/null && grep -qE '"tries": *[23]' /opt/uru/move.json &&
      well /opt/daedalus-agent/bin/daedalus-agent
  else
    [ -e /etc/systemd/system/uru.service ] && [ ! -e /opt/uru/move.json ] &&
      [ ! -e /etc/systemd/system/daedalus-agent.service ] && well /opt/uru/bin/uru
  fi
}

while :; do
  if works daedalus-agent && works uru && works daedalus-agent; then
    bad "both services work"
  fi
  n=$(pgrep -xc conmon)
  [ "$n" -le "$apps" ] || bad "$n containers, and there are to be $apps"
  if [ ! -e /var/test/go ] || rests; then
    [ -e /var/test/go ] && touch /var/test/rests && sync && systemctl poweroff --force
    exit
  fi
  sleep 0.2
done
