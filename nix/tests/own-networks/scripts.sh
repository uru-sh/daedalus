#!/usr/bin/env bash
# The scripts of platform/own-networks on a real podman without root: the door
# joins an app's network while it runs, is on all of them when it starts again,
# and a network whose app is gone goes. And what an app reaches meanwhile.
#
# Run by agent/e2e-networks.sh, which gives it a podman of its own, an image
# with python, a Traefik and something outside: E2E_PODMAN, E2E_IMAGE,
# E2E_TRAEFIK, E2E_OUTSIDE.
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
make networks "$scripts/own-networks.sh" <<<"LIST=$work/list PODMAN=$E2E_PODMAN SHUT=$work/shut LOCK=$work/lock"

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
join $p-quiet-net $p-door 10.241.7.254 login.example.org
L

echo "- the door starts before any app has a network"
podman network create "$p-home-net" >/dev/null
door
[ "$(on "$p-door")" = "$p-home-net " ] || fail "the door is on $(on "$p-door")"
born=$(podman inspect --format '{{.State.Pid}}' "$p-door")

echo "- it joins theirs while it runs, and what is open stays open"
podman run --rm --network "$p-home-net" "$E2E_IMAGE" python3 -c \
  "import urllib.request as r; print(r.urlopen('http://$p-door:8080/slow', timeout=20).read().decode().count('line'))" >"$work/open" &
open=$!
sleep 1
app quiet 10.241.7.0/24
own --opt=isolate=true "$p-out-net"
app loud 10.241.8.0/24 --network "$p-out-net"
wait "$open"
[ "$(cat "$work/open")" = 20 ] || fail "the open visit was cut: $(cat "$work/open") of 20"
[ "$(podman inspect --format '{{.State.Pid}}' "$p-door")" = "$born" ] || fail "the door was started again"
can visit "$p-door" "$p-quiet"
can visit "$p-door" "$p-loud"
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
[ "$(on "$p-door")" = "$p-home-net $p-loud-net $p-quiet-net " ] || fail "the door is on $(on "$p-door")"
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

# The rules are the real ones, for a real Traefik in the door's place.
echo "- the real door gives a closed app the sign-in and nothing else, by IPv6 too"
podman rm -f -t0 "$p-door" "$p-taken" >/dev/null
cat >"$work/list" <<L
net $p-shut-net 10.241.12.0/24
join $p-shut-net $p-door 10.241.12.254 login.example.org
L
mkdir "$work/rules"
evaluate() { nix --extra-experimental-features nix-command eval --impure "$@"; }
closed=$(evaluate --raw --expr "import $scripts/from-closed.nix [ \"10.241.12.0/24\" ]")
CLOSED=$closed evaluate --json --expr "import $scripts/../../modules/traefik/own-networks-rules.nix {
  fromClosed = builtins.getEnv \"CLOSED\";
  signIn = \"login.example.org\";
}" >"$work/rules/closed.yml"
# The home's own route to its database, with a page in the database's place.
rule=$(cat "$scripts"/../../modules/*/assets/traefik-tcp.yml)
rule=${rule//@baseDomain@/example.org}
rule=${rule//pg:5432/$p-plain:8080}
# No certificate of a real name: Traefik makes one itself.
rule=${rule/certResolver: dns-cloudflare/}
printf "%s\n" "${rule/@notClosed@/" && !($closed)"}" >"$work/rules/database.yml"
jq -n --arg at "http://$p-plain:8080" '{
  tls: {options: {"tls-opts": {}}},
  http: {
    routers: {
      pages: {rule: "PathPrefix(`/`)", entryPoints: ["web", "cfweb"], service: "page"},
      "pages-tls": {rule: "Host(`photos.example.org`) || Host(`login.example.org`)", entryPoints: ["websecure"], service: "page", tls: {options: "tls-opts@file"}}
    },
    services: {page: {loadBalancer: {servers: [{url: $at}]}}}
  }
}' >"$work/rules/pages.yml"
podman run -d --name "$p-door" --network "$p-home-net" -p 127.0.0.1::80 -v "$work/rules:/rules:ro" "$E2E_TRAEFIK" \
  --providers.file.directory=/rules --entrypoints.web.address=:80 --entrypoints.cfweb.address=:8888 \
  --entrypoints.websecure.address=:443 --entrypoints.postgres.address=:5432 --entrypoints.traefik.address=:8080 \
  --metrics.prometheus=true --metrics.prometheus.entryPoint=traefik --metrics.prometheus.manualRouting=true >/dev/null
app shut 10.241.12.0/24
# WHO AT PORT HOST PATH: the status of the answer, or none.
asks() {
  podman exec -i "$1" python3 - "${@:2}" 2>/dev/null <<'P' || echo none
import http.client, socket, ssl, sys
at, port, host, path = sys.argv[1:]
s = socket.create_connection((at, int(port)), 5)
if port in ("443", "5432"):
    tls = ssl.create_default_context()
    tls.check_hostname, tls.verify_mode = False, ssl.CERT_NONE
    s = tls.wrap_socket(s, server_hostname=host)
c = http.client.HTTPConnection(host)
c.sock = s
c.request("GET", path)
print(c.getresponse().status)
P
}
gets() { # STATUS WHO AT PORT HOST PATH
  local got
  got=$(asks "${@:2}")
  [ "$got" = "$1" ] || fail "$2 asked $3 on port $4 for $5$6 and got $got, not $1"
}
page=$(podman port "$p-door" 80)
for _ in $(seq 50); do
  if curl -fsS -o /dev/null "http://$page/" 2>/dev/null; then break; fi
  sleep 0.2
done
# Those who may: this computer by its port, and the home's own.
can curl -fsS "http://$page/"
home=$(at "$p-door" "$p-home-net")
gets 200 "$p-plain" "$home" 80 photos.example.org /
gets 200 "$p-plain" "$home" 443 photos.example.org /
gets 200 "$p-plain" "$home" 8080 photos.example.org /metrics
gets 200 "$p-plain" "$home" 5432 postgres.example.org /
# The address every network gives the door by itself.
near=
# Each waits a second or two before it uses its own.
for who in door shut; do
  for _ in $(seq 50); do
    podman exec "$p-$who" grep -q '^fe80.* c0 ' /proc/net/if_inet6 || break
    sleep 0.2
  done
done
while read -r hex _; do
  one=$(sed 's/..../&:/g; s/:$//' <<<"$hex")%eth0
  [ "$(asks "$p-shut" "$one" 80 login.example.org /)" = none ] || near=$one
done < <(podman exec "$p-door" grep ^fe80 /proc/net/if_inet6)
[ -n "$near" ] || fail "the app finds no door by IPv6, so this sees nothing"
gets 200 "$p-shut" 10.241.12.254 80 login.example.org /
gets 200 "$p-shut" 10.241.12.254 443 login.example.org /
for door in 10.241.12.254 "$near"; do
  gets 403 "$p-shut" "$door" 80 photos.example.org /
  # Refused by the page's name already: its options are not the rule's.
  gets 421 "$p-shut" "$door" 443 photos.example.org /
  gets 403 "$p-shut" "$door" 8888 photos.example.org /
  gets 403 "$p-shut" "$door" 8080 photos.example.org /metrics
  # Traefik's own word for no such page, and not the database's.
  gets 404 "$p-shut" "$door" 5432 postgres.example.org /
done
echo "- turned off again, the networks it made go"
podman rm -fa -t0 >/dev/null
can podman network exists "$p-loud-net"
rm "$work/list"
"$work/networks" clean
[ -z "$(podman network ls -q --filter label=daedalus.own)" ] || fail "some stay: $(podman network ls)"
can podman network exists "$p-home-net"
echo OWN_NETWORKS_OK
