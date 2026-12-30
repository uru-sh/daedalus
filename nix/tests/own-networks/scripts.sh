#!/usr/bin/env bash
# The scripts of platform/own-networks on a real podman without root: the door
# joins an app's network while it runs, is on all of them when it starts again,
# and a network whose app is gone goes. And what an app reaches meanwhile.
#
# Run by agent/e2e-networks.sh, which gives it a podman of its own, an image
# with python and something outside: E2E_PODMAN, E2E_IMAGE, E2E_OUTSIDE.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
scripts="$here/../../platform/own-networks"
p="${E2E_NAME:-e2e}"
work="$(mktemp -d /tmp/own-networks.XXXXXX)"
trap '"$E2E_PODMAN" rm -fa -t0 >/dev/null 2>&1 || :; rm -r "$work"' EXIT

# As own-networks.nix puts them together: in podman's own network /run is another
# one, so each tool is named by where it really is.
tools=
for tool in awk grep sort flock ip; do
  tools+="$(dirname "$(readlink -f "$(command -v "$tool")")"):"
done
bash=$(readlink -f "$(command -v bash)")
make() { # NAME FILE, its constants on stdin
  { printf '#!%s\nset -euo pipefail\nPATH=%s$PATH\n' "$bash" "$tools" && cat && cat "$2"; } >"$work/$1"
  chmod +x "$work/$1"
}
make shut "$scripts/shut.sh" <<<"LIST=$work/list"
make networks "$scripts/own-networks.sh" <<<"LIST=$work/list PODMAN=$E2E_PODMAN SHUT=$work/shut LOCK=$work/lock
CURL=$(readlink -f "$(command -v curl)") LIMIT=\${LIMIT:-60}"

podman() { "$E2E_PODMAN" "$@"; }
fail() {
  echo "FAILED: $*" >&2
  exit 1
}
can() { "$@" >/dev/null 2>&1 || fail "it cannot: $*"; }
cannot() { ! "$@" >/dev/null 2>&1 || fail "it can: $*"; }
python() { podman exec "$1" python3 -c "$2"; }
visit() { python "$1" "import urllib.request as r; print(r.urlopen('http://$2:8080', timeout=3).read().decode())"; }
knows() { python "$1" "import socket; print(socket.gethostbyname('$2'))"; }
outside() { python "$1" "import socket; socket.create_connection(('${E2E_OUTSIDE%:*}', ${E2E_OUTSIDE##*:}), 5)"; }
send() { python "$1" "import socket; socket.socket(socket.AF_INET, socket.SOCK_DGRAM).sendto(b'$3', ('$2', 9998))" 2>/dev/null || :; }
at() { podman inspect --format "{{(index .NetworkSettings.Networks \"$2\").IPAddress}}" "$1"; }
on() { podman inspect --format '{{range $n, $_ := .NetworkSettings.Networks}}{{println $n}}{{end}}' "$1" | grep . | sort | tr '\n' ' '; }
# The address its visits outside come from.
way() { python "$1" "import socket; s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.connect(('${E2E_OUTSIDE%:*}', 9)); print(s.getsockname()[0])"; }
start() { # NAME WORDS...
  local name=$1
  shift
  podman run -d --name "$name" -v "$here/part.py":/part.py:ro "$@" "$E2E_IMAGE" python3 /part.py >/dev/null
  for _ in $(seq 50); do
    if visit "$name" 127.0.0.1 >/dev/null 2>&1; then return; fi
    sleep 0.2
  done
  fail "$name does not run"
}
# What its unit does: nothing of an app is in the command.
door() {
  "$work/networks" clean
  start "$p-door" --network "$p-home-net"
  "$work/networks" joins "$p-door"
}
own() { podman network create --label=daedalus.own=1 "$@" >/dev/null; }
app() { # NAME SUBNET WORDS...: what its unit does, and its network's
  local name=$1
  own --subnet "$2" --internal "$p-$name-net"
  shift 2
  "$work/networks" joined "$p-$name-net"
  "$work/networks" shut
  start "$p-$name" "$@" --network "$p-$name-net"
  "$work/networks" shut
}
cat >"$work/list" <<L
net $p-quiet-net 10.241.7.0/24
net $p-loud-net 10.241.8.0/24
net $p-out-net -
net $p-late-net 10.241.9.0/24
join $p-loud-net $p-door 10.241.8.254 -
join $p-late-net $p-door 10.241.9.254 -
join $p-out-net $p-door - -
join $p-quiet-net $p-door 10.241.7.254 login.example.org
L

echo "- the door starts before any app has a network"
podman network create "$p-home-net" >/dev/null
door
[ "$(on "$p-door")" = "$p-home-net " ] || fail "the door is on $(on "$p-door")"
way=$(way "$p-door")
born=$(podman inspect --format '{{.State.Pid}}' "$p-door")

echo "- it joins theirs while it runs, and what is open stays open"
podman run --rm --network "$p-home-net" "$E2E_IMAGE" python3 -c \
  "import urllib.request as r; print(r.urlopen('http://$p-door:8080/slow', timeout=20).read().decode().count('line'))" >"$work/open" &
open=$!
sleep 1
app quiet 10.241.7.0/24
own --opt=isolate=true --opt=metric=200 "$p-out-net"
"$work/networks" joined "$p-out-net"
app loud 10.241.8.0/24 --network "$p-out-net"
wait "$open"
[ "$(cat "$work/open")" = 20 ] || fail "the open visit was cut: $(cat "$work/open") of 20"
[ "$(podman inspect --format '{{.State.Pid}}' "$p-door")" = "$born" ] || fail "the door was started again"
can visit "$p-door" "$p-quiet"
can visit "$p-door" "$p-loud"
[[ "$(on "$p-door")" = *"$p-out-net "* ]] || fail "the door is on $(on "$p-door")"
[ "$(way "$p-door")" = "$way" ] || fail "the door goes outside from $(way "$p-door"), an app's network, and not from $way"
can "$work/networks" joins "$p-door"

echo "- a closed app has the sign-in at the door, and nothing outside"
[ "$(knows "$p-quiet" login.example.org)" = 10.241.7.254 ] || fail "the sign-in is at $(knows "$p-quiet" login.example.org)"
can visit "$p-quiet" login.example.org
cannot outside "$p-quiet"
cannot knows "$p-quiet" one.one.one.one
can outside "$p-loud"

echo "- no app reaches another"
quiet=$(at "$p-quiet" "$p-quiet-net")
start "$p-plain" --network "$p-home-net"
for who in loud plain; do
  cannot knows "$p-$who" "$p-quiet"
  cannot visit "$p-$who" "$quiet"
done
for net in loud out; do
  cannot visit "$p-quiet" "$(at "$p-loud" "$p-$net-net")"
  cannot visit "$p-plain" "$(at "$p-loud" "$p-$net-net")"
done
cannot knows "$p-quiet" "$p-loud"

# That it is the rules that hold these back is seen in the agent's test, where
# they are taken away once.
echo "- not by a datagram either"
for who in loud plain door; do send "$p-$who" "$quiet" "from-$who"; done
sleep 0.5
got=$(visit "$p-door" "$p-quiet")
[[ "$got" = *from-door* && "$got" != *from-loud* && "$got" != *from-plain* ]] || fail "it got: $got"

echo "- the door that starts again is on all of them, and one that is not there stops nothing"
podman rm -f -t0 "$p-door" >/dev/null
door
[ "$(on "$p-door")" = "$p-home-net $p-loud-net $p-out-net $p-quiet-net " ] || fail "the door is on $(on "$p-door")"
[ "$(at "$p-door" "$p-quiet-net")" = 10.241.7.254 ] || fail "the door is at $(at "$p-door" "$p-quiet-net")"
can visit "$p-door" "$p-quiet"
can visit "$p-quiet" login.example.org

echo "- the network of an app that is gone goes at the door's next start"
podman rm -f -t0 "$p-quiet" >/dev/null
sed -i "/$p-quiet-net/d" "$work/list"
"$work/networks" clean
can podman network exists "$p-quiet-net"
can visit "$p-door" "$p-loud"
podman rm -f -t0 "$p-door" >/dev/null
door
cannot podman network exists "$p-quiet-net"
can visit "$p-door" "$p-loud"

echo "- an app that has the door's address, or a network of another range, keeps no door from starting"
podman rm -f -t0 "$p-door" >/dev/null
cat >"$work/list" <<L
net $p-taken-net 10.241.10.0/24
net $p-moved-net 10.241.11.0/24
net $p-loud-net 10.241.8.0/24
join $p-taken-net $p-door 10.241.10.254 -
join $p-moved-net $p-door 10.241.11.254 -
join $p-loud-net $p-door 10.241.8.254 -
L
own --subnet 10.241.10.0/24 --internal "$p-taken-net"
start "$p-taken" --network "$p-taken-net:ip=10.241.10.254"
own --subnet 10.241.21.0/24 --internal "$p-moved-net"
if "$work/networks" clean && start "$p-door" --network "$p-home-net" && "$work/networks" joins "$p-door" 2>"$work/said"; then
  fail "it does not say that the door is not on every network"
fi
for net in taken moved; do
  grep -q "$p-door is not on $p-$net-net" "$work/said" || fail "it said: $(cat "$work/said")"
done
[ "$(on "$p-door")" = "$p-home-net $p-loud-net " ] || fail "the door is on $(on "$p-door")"
can visit "$p-door" "$p-loud"

# A door that has rules for a closed app tries them itself, in the door's place.
for its in "$scripts"/../../modules/*/own-networks-test.sh; do
  # shellcheck source=/dev/null
  . "$its"
done

echo "- turned off again, the networks it made go"
podman rm -fa -t0 >/dev/null
can podman network exists "$p-loud-net"
rm "$work/list"
"$work/networks" clean
[ -z "$(podman network ls -q --filter label=daedalus.own)" ] || fail "some stay: $(podman network ls)"
can podman network exists "$p-home-net"
echo OWN_NETWORKS_OK
