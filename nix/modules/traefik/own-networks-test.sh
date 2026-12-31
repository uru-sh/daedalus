# shellcheck shell=bash
# A real Traefik with the rules of own-networks-rules.nix, and a closed app that
# asks it. Run inside nix/tests/own-networks/scripts.sh, with its words.
folder="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
image="docker.io/library/traefik@sha256:1b619d8d1a5b81c0669c88bb131d09e8fbf578f5105e6d4bc516121ef7db0a09"
echo "- the real door gives a closed app the sign-in and nothing else, by IPv6 too"
podman rm -f -t0 "$p-door" "$p-taken" >/dev/null
cat >"$work/list" <<L
net $p-shut-net 10.241.12.0/24
join $p-shut-net $p-door 10.241.12.254 login.example.org
L
mkdir "$work/rules"
evaluate() { nix --extra-experimental-features nix-command eval --impure "$@"; }
closed=$(evaluate --raw --expr "import $scripts/from-closed.nix [ \"10.241.12.0/24\" ]")
CLOSED=$closed evaluate --json --expr "import $folder/own-networks-rules.nix {
  refused = [ \"10.241.12.0/24\" ];
  fromClosed = builtins.getEnv \"CLOSED\";
  signIn = \"login.example.org\";
}" >"$work/closed.yml"
# The home's own route to its database, with a page in the database's place.
rule=$(cat "$scripts"/../../modules/*/assets/traefik-tcp.yml)
rule=${rule//@baseDomain@/example.org}
place=$(sed -n 's/^ *- address: "\(.*\)"$/\1/p' <<<"$rule")
[ -n "$place" ] || fail "the route to the database has no address"
rule=${rule//"$place"/$p-plain:8080}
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
podman image exists "$image" || podman pull -q "$image" >/dev/null
podman run -d --name "$p-door" --network "$p-home-net" -p 127.0.0.1::80 -v "$work/rules:/rules:ro" "$image" \
  --providers.file.directory=/rules --entrypoints.web.address=:80 --entrypoints.cfweb.address=:8888 \
  --entrypoints.websecure.address=:443 --entrypoints.postgres.address=:5432 --entrypoints.traefik.address=:8080 \
  --metrics.prometheus=true --metrics.prometheus.entryPoint=traefik --metrics.prometheus.manualRouting=true >/dev/null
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
echo "- a closed app that comes is not started while the door would give it a page"
own --subnet 10.241.12.0/24 --internal "$p-shut-net"
"$work/networks" joined "$p-shut-net"
"$work/networks" shut
SECONDS=0
if LIMIT=4 "$work/networks" refused "$p-shut-net" 2>"$work/said"; then fail "it would be started unguarded"; fi
grep -q "not started: .*$p-door would still give it .*$p-shut-net is not loaded" "$work/said" || fail "it said: $(cat "$work/said")"
[ "$SECONDS" -lt 15 ] || fail "it waited $SECONDS seconds"
# The rule comes while it waits, and it asks from its first moment on.
(sleep 2 && mv "$work/closed.yml" "$work/rules/") &
"$work/networks" refused "$p-shut-net"
got=$(podman run --rm --network "$p-shut-net" "$E2E_IMAGE" python3 -c "
import http.client, time
for _ in range(20):
    c = http.client.HTTPConnection('10.241.12.254', 80, timeout=5)
    c.request('GET', '/', headers={'Host': 'photos.example.org'})
    print(c.getresponse().status)
    time.sleep(0.1)" | sort | uniq -c | xargs)
[ "$got" = "20 403" ] || fail "it got: $got"
start "$p-shut" --network "$p-shut-net"
"$work/networks" shut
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
