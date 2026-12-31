#!/usr/bin/env bash
# Apps on a Mac, from a fresh data folder to nothing left: the real agent, the
# real helper signed ad hoc, a real Linux. An app of one part and one of three,
# Postgres among them, start and open at their names alone, survive hard kills
# while rows are written and while they start, a version that destroys the
# database, a new image and one that does not start, and are removed. The three
# parts start in order, no other app reaches them, each one killed comes back
# alone, and an update whose part never answers goes back whole. Its memory
# follows the apps, and it says how long the others were away for that.
#
#   e2e.sh IMAGE [IMAGE2]
#   e2e.sh memory          that part alone, with the Linux every Mac downloads
#
# IMAGE is a folder image.sh wrote (linux-arm64.tar.xz, pin.json); IMAGE2,
# another one, for the replacement. Needs Rust, Xcode's tools and the network
# (three images from Docker Hub); no administrator. Takes about a quarter of an hour.
# It touches its own folder in the home folder and one launchd job of its own,
# and removes both. An installed agent is left alone. Prints E2E_OK.
set -euo pipefail

[ $# -ge 1 ] || { echo "usage: $0 IMAGE [IMAGE2] | memory" >&2; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
agent="$here/../.."
if [ "$1" != memory ]; then
  one="$(cd "$1" && pwd)"
  two="$(cd "${2:-$1}" && pwd)"
fi
service="$(plutil -extract service raw "$agent/names/names.json")"
work="$(mktemp -d "$HOME/apps-e2e.XXXXXX")"
export DAEDALUS_AGENT_DATA_DIR="$work/d"
linux="$work/d/linux"
port=28112
started=()

say() { printf '%s  %s\n' "$(date +%T)" "$*"; }
fail() {
  echo "FAILED: $*" >&2
  tail -20 "$work/agent.log" "$linux/own/helper.log" >&2 2>/dev/null || true
  exit 1
}
clean() {
  for p in ${started[@]+"${started[@]}"}; do kill "$p" 2>/dev/null || true; done
  if [ -e "$linux/machine.json" ]; then "$work/bin/$service-linux" remove "$linux" || true; fi
  rm -rf "$work"
}
trap clean EXIT
a() { "$work/bin/$service" "$@"; }
h() { "$work/bin/$service-linux" "$1" "$linux" "${@:2}"; }
field() { plutil -extract "$1" raw - 2>/dev/null || true; }
now() { perl -MTime::HiRes=time -e 'printf "%.2f", time'; }
since() { perl -e 'printf "%.1f s", $ARGV[1] - $ARGV[0]' "$1" "$(now)"; }
# until SECONDS WORDS COMMAND…
until_() {
  local end=$((SECONDS + $1)) what="$2"
  shift 2
  until "$@" >/dev/null 2>&1; do
    [ $SECONDS -lt $end ] || fail "$what"
    sleep 0.1
  done
}
off() { ! h state | grep -q '"running":true'; }
pin() { # folder: what the agent is told to run
  python3 - "$1" "http://127.0.0.1:$port/$2/linux-arm64.tar.xz" "$work/d/linux-pin.json" <<'P'
import json, sys
p = json.load(open(sys.argv[1] + "/pin.json"))
p["from"] = sys.argv[2]
json.dump(p, open(sys.argv[3], "w"))
P
}
address() { # app: where the agent's front opens it
  local at
  at=$(lsof -nP -a -p "$serving" -iTCP -sTCP:LISTEN -Fn | sed -n 's/^n127\.0\.0\.1://p' | head -1)
  echo "http://$1.localhost:$at"
}
opens() { # app: until the front has a port, which it looks for each second
  until_ 20 "nothing opens $1" opened "$1"
}
opened() { address "$1" | grep -q "localhost:[0-9]"; }
call() { # one call to the agent inside, as the Mac'"'"'s agent makes it
  python3 - "$linux/own/calls.sock" "$1" <<'P'
import socket, sys
s = socket.socket(socket.AF_UNIX)
s.connect(sys.argv[1])
s.sendall(sys.argv[2].encode() + b"\n")
print(s.makefile().readline().strip())
P
}

inside() { # podman as the apps' user, in the Linux; what it answers
  local said
  said="$(call "$(perl -MJSON::PP -e 'print encode_json({podman => {args => [@ARGV], env => undef, limit => {secs => 60, nanos => 0}}})' -- "$@")")"
  perl -MJSON::PP -e 'my $s = decode_json($ARGV[0]); die "$s->{Err}\n" unless exists $s->{Ok}; print $s->{Ok}' -- "$said"
}
of() { inside container inspect "--format=$2" "daedalus-$1"; }

add() { # a row, noted once it was answered
  curl -fsS -m 2 -o /dev/null -H 'content-type: application/json' \
    -d "{\"id\":$1,\"said\":\"$1\"}" "$notes/notes" 2>/dev/null && echo "$1" >>"$work/answered"
}
kept() { # every row that was answered is there
  curl -fsS "$notes/notes?select=id" |
    python3 -c '
import json, sys
have = {r["id"] for r in json.load(sys.stdin)}
want = {int(l) for l in open(sys.argv[1])}
print(len(want), "answered,", len(want - have), "lost")
sys.exit(bool(want - have) or not want)' "$work/answered"
}
removed() { # no file, no job, no program
  local job
  job=$(plutil -extract label raw "$linux/machine.json")
  a containers remove-all --sure
  [ ! -e "$linux" ] && [ ! -e "$work/d/containers" ] || fail "files stay"
  if launchctl print "gui/$(id -u)/$job" >/dev/null 2>&1; then fail "the job stays"; fi
  if pgrep -f "$work/bin/$service-linux" >/dev/null; then fail "a program stays"; fi
  say "removed: no file, no job, no program"
}

# ── the memory follows the apps ───────────────────────────────────────────
machine() { pgrep -f "$work/bin/$service-linux(\.real)? run"; }
size() { plutil -extract memory_mb raw "$linux/machine.json"; }
# The two apps, and "Big", which asks for this much and has this image.
bigger() { # MB FILE [IMAGE]
  perl -MJSON::PP -0777 -ne 'BEGIN { ($mb, $image) = splice(@ARGV, 0, 2) }
    my $plan = decode_json($_);
    my $big = decode_json(encode_json($plan->{apps}{web}));
    ($big->{name}, $big->{route}{name}) = ("Big", "big.localhost");
    $big->{runs}{web}{limits} = {memoryMb => 0 + $mb};
    $big->{runs}{web}{image} = $image if $image;
    ($plan->{apps}{big}, $plan->{homes}{big}) = ($big, 1);
    print encode_json($plan)' "$1" "${3:-}" "$here/e2e/two-apps.json" >"$2"
}
# How long "notes", which has a database, is away while a command runs, in seconds.
watched() { # COMMAND…
  touch "$work/watching"
  while [ -e "$work/watching" ]; do
    if curl -fsS -m 2 -o /dev/null "$notes/notes?limit=1" 2>/dev/null; then echo "$(now) 1"; else echo "$(now) 0"; fi
    sleep 0.2
  done >"$work/seen" &
  local watcher=$! did=0
  "$@" >"$work/said" 2>&1 || did=$?
  sleep 1
  rm "$work/watching"
  wait "$watcher" || true
  away=$(awk '!$2 && !from { from = $1 } $2 && from { if ($1 - from > most) most = $1 - from; from = 0 }
    { last = $1 }
    END { if (from && last - from > most) most = last - from; printf "%.1f", most }' "$work/seen")
  return "$did"
}
both_open() {
  until_ 90 "web is not back" curl -fsS -m 2 -o /dev/null "$web/"
  until_ 90 "notes is not back" curl -fsS -m 2 -o /dev/null "$notes/notes?limit=1"
  rows=$(kept) || fail "a row that was answered is gone: $rows"
}
# With the two apps up, and it leaves them up.
memory() {
  local gb least need more half two="$here/e2e/two-apps.json" ran
  web=$(address web) notes=$(address notes)
  until_ 30 "notes takes no row" add 9000001
  gb=$(($(sysctl -n hw.memsize) / 1073741824))
  least=$((gb / 4))
  if [ "$least" -lt 2 ]; then least=2; elif [ "$least" -gt 4 ]; then least=4; fi
  least=$((least * 1024)) half=$((gb * 512))
  need=$((least + 952)) more=$((least + 1464))
  bigger "$need" "$work/big.json"
  bigger $((half + 5000)) "$work/toobig.json" "docker.io/library/nginx@sha256:$(printf '0%.0s' {1..64})"

  [ "$(size)" = "$least" ] && [ ! -e "$linux/size.json" ] || fail "apps that ask for nothing do not have the least"
  say "memory: a Mac of $gb GB starts with $least MB"

  ran=$(machine)
  watched a containers apply "$work/big.json" || fail "it did not grow: $(cat "$work/said")"
  [ "$(size)" = "$more" ] && [ "$(cat "$linux/size.json")" = "$more" ] || fail "it has $(size) MB, not $more"
  [ "$(machine)" != "$ran" ] || fail "it did not start again"
  opens big
  curl -fsS "$(address big)/" >/dev/null || fail "big does not open"
  both_open
  say "memory: $more MB for one app more. The others were away for $away s"

  ran=$(machine)
  watched a containers apply "$work/big.json" || fail "$(cat "$work/said")"
  [ "$away" = 0.0 ] || fail "asked for the same again, notes was away for $away s"
  kill -9 "$serving"
  serve
  # It looks at its apps once a minute.
  sleep 72
  both_open
  [ "$(machine)" = "$ran" ] && [ "$(size)" = "$more" ] || fail "it started again for nothing"
  say "memory: asked for the same again, and the agent started again: nobody was away"

  if watched a containers apply "$work/toobig.json"; then fail "more than half of the Mac was given"; fi
  grep -q "Big needs .* of memory. This Mac has .* for all its apps" "$work/said" || fail "$(cat "$work/said")"
  [ "$(machine)" = "$ran" ] && [ "$away" = 0.0 ] || fail "an app that is too big took the others away"
  say "memory: too big is refused before a download: $(cat "$work/said")"

  # Web runs, and answers no more. That keeps no other app here.
  inside exec daedalus-web.web sh -c \
    'echo "events {} http { server { listen 81; } }" >/etc/nginx/nginx.conf && nginx -s reload' >/dev/null
  t=$(now)
  a containers apply "$two" >"$work/said" 2>&1 || fail "big stays, because web does not answer: $(cat "$work/said")"
  [ "$(size)" = "$least" ] || fail "it did not get smaller"
  say "memory: big left beside an app that does not answer, in $(since "$t"): $least MB"
  inside rm --force daedalus-web.web >/dev/null
  until_ 120 "web is not back" curl -fsS -m 2 -o /dev/null "$web/"
  both_open

  # A size that does not start: here every one but the least.
  mv "$work/bin/$service-linux" "$work/bin/$service-linux.real"
  cat >"$work/bin/$service-linux" <<X
#!/bin/sh
if [ "\$1" = start ] && ! grep -Eq '"memory_mb": $least,?\$' "\$2/machine.json"; then
  echo "refused by the test" >&2
  exit 1
fi
exec "\$0.real" "\$@"
X
  chmod +x "$work/bin/$service-linux"
  if watched a containers apply "$work/big.json"; then fail "a size that does not start was taken"; fi
  grep -q "refused by the test. Restart this Mac, and try again. What ran before runs again" "$work/said" || fail "$(cat "$work/said")"
  both_open
  [ "$(size)" = "$least" ] || fail "it did not go back to $least MB"
  say "memory: a size that does not start: what ran before is back. The others were away for $away s"
  ran=$(machine)
  if watched a containers apply "$work/big.json"; then fail "a size that does not start was taken"; fi
  grep -q "refused by the test.*Nothing was started" "$work/said" || fail "$(cat "$work/said")"
  [ "$(machine)" = "$ran" ] && [ "$away" = 0.0 ] || fail "a size that was refused was tried again"
  say "memory: asked again it says the same, and nobody is away"
  mv "$work/bin/$service-linux.real" "$work/bin/$service-linux"
  # A Mac that was restarted tries it again.
  kill -9 "$serving"
  serve
  until_ 30 "the front did not come back" curl -fsS -m 2 -o /dev/null "$web/"
  a containers apply "$work/big.json" >/dev/null || fail "it is refused for good"
  [ "$(size)" = "$more" ] || fail "it did not grow after a restart"
  watched a containers apply "$two" || fail "$(cat "$work/said")"
  both_open
  [ "$(size)" = "$least" ] || fail "it did not get smaller"
  say "memory: and $least MB once it left. The others were away for $away s"
  # Switched off, a database may lose what it wrote last.
  grep -q "Linux stopped" "$linux/own/helper.log" || fail "the Linux never ended by itself"
  if grep "switched off" "$linux/own/helper.log"; then fail "the Linux did not end by itself"; fi
  say "memory: the Linux ended by itself each time; rows $rows"
}

# ── what is tested ────────────────────────────────────────────────────────
say "building"
mkdir -p "$work/bin" "$work/d" "$work/www" "$work/Picked"
(cd "$agent" && cargo build --locked --bin "$service")
cp "${CARGO_TARGET_DIR:-$agent/target}/debug/$service" "$work/bin/"
"$here/helper.sh" "$work/bin/$service-linux" -
# It reaches nobody: no feed, no home.
cat >"$work/d/config.toml" <<'X'
updates = "report"
telemetry = "off"
settings_address = "127.0.0.1:9"
allow = []
allow_version = 2
X
serve() {
  "$work/bin/$service" serve >>"$work/agent.log" 2>&1 &
  serving=$!
  started+=("$serving")
  until_ 20 "the agent does not answer" a containers status
}
if [ "$1" = memory ]; then
  serve
  a containers on >/dev/null
  a containers apply "$here/e2e/two-apps.json" >/dev/null
  opens web
  memory
  removed
  echo E2E_OK
  exit
fi
ln -s "$one" "$work/www/one"
ln -s "$two" "$work/www/two"
mkdir "$work/www/broken" "$work/broken"
tar -xf "$one/linux-arm64.tar.xz" -C "$work/broken"
head -c 1000000 /dev/zero >"$work/broken/kernel"
tar -cf "$work/www/broken/linux-arm64.tar.xz" -C "$work/broken" kernel initrd root.img
python3 - "$one/pin.json" "$work/www/broken" <<'P'
import hashlib, json, os, sys
p, f = json.load(open(sys.argv[1])), sys.argv[2] + "/linux-arm64.tar.xz"
p["builds"]["mac-arm64"].update(digest="sha256:" + hashlib.sha256(open(f, "rb").read()).hexdigest(), size=os.path.getsize(f))
json.dump(p, open(sys.argv[2] + "/pin.json", "w"))
P
rm -rf "$work/broken"
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$work/www" >/dev/null 2>&1 &
started+=($!)
pin "$one" one
serve

# ── first start ───────────────────────────────────────────────────────────
if a allow | grep -q '^o[nf]* *apps '; then fail "a screen offers apps before 10.5"; fi
a containers on >/dev/null
[ ! -e "$linux" ] || fail "something was brought before an app needed it"
t=$(now)
a containers apply "$here/e2e/two-apps.json"
say "two apps from nothing, downloads included: $(since "$t")"
opens web
web=$(address web) notes=$(address notes)
# "It runs." is said of what is on the disk: a database's first files too.
kill -9 "$(pgrep -f "$work/bin/$service-linux run")"
sleep 1
until_ 90 "killed right after its first start, the database is broken" \
  curl -fsS -m 2 "$notes/notes?limit=1"
say "killed right after the first start: whole"
until_ 90 "killed right after its first start, the page is gone" curl -fsS -m 2 -o /dev/null "$web/"
curl -fsS "$web/" | grep -q "served by the small Linux" || fail "web"
curl -fsS "$notes/notes" | grep -q '^\[\]$' || fail "notes"

# ── through the front alone ───────────────────────────────────────────────
helper=$(pgrep -f "$work/bin/$service-linux run")
if lsof -nP -a -p "$helper" -iTCP -sTCP:LISTEN | tail -n +2 | grep .; then
  fail "the Linux has a port of its own"
fi
if lsof -nP -a -p "$serving" -iTCP -sTCP:LISTEN | tail -n +2 | grep -vE ' (127\.0\.0\.1|\[::1\]):'; then
  fail "the front listens beyond this Mac"
fi
[ "$(curl -s -o /dev/null -w '%{http_code}' -H 'Host: example.org' "http://127.0.0.1:${web##*:}/")" = 404 ] || fail "another name opens something"
say "the apps open at their names, on this Mac alone"

# ── an app has parts ──────────────────────────────────────────────────────
parts="notes.db notes.page notes.web"
in_order() {
  local db page web
  db=$(of notes.db "{{.State.StartedAt.UnixNano}}")
  page=$(of notes.page "{{.State.StartedAt.UnixNano}}")
  web=$(of notes.web "{{.State.StartedAt.UnixNano}}")
  if [ "$web" -le "$db" ] || [ "$web" -le "$page" ]; then fail "the parts did not start in order"; fi
  if call '{"wrote":"daedalus-notes.web"}' | grep -qi "connection refused"; then fail "a part started before its database answered"; fi
}
in_order
[ "$(of notes.db "{{.Config.StopTimeout}}")" -eq 60 ] || fail "the time to stop"
[ "$(of notes.web "{{.Config.StopTimeout}}")" -eq 30 ] || fail "the time to stop"
if inside exec daedalus-web.web cat /proc/1/comm | grep -q nginx; then fail "no small init process: is catatonit in the image?"; fi
inside exec daedalus-notes.page getent hosts notes-db >/dev/null || fail "a part does not know another by its name"
if inside exec daedalus-web.web getent hosts notes-db >/dev/null 2>&1; then fail "another app knows the name of a part"; fi
db=$(of notes.db "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}" | xargs)
inside exec daedalus-notes.page nc -z -w 3 "$db" 5432 || fail "a part does not reach another"
if inside exec daedalus-web.web nc -z -w 3 "$db" 5432 2>/dev/null; then fail "another app reaches a part"; fi
say "three parts, in order; no other app knows or reaches them"
pids() { for p in $parts; do echo "$p $(of "$p" "{{.State.Running}} {{.State.Pid}}")"; done; }
again() { [ "$(pids | grep -c " true ")" -eq 3 ] && [ "$(pids | grep "^$1 ")" != "$(grep "^$1 " <<<"$before")" ]; }
for one_part in $parts; do
  before=$(pids)
  inside kill "daedalus-$one_part" >/dev/null
  until_ 90 "$one_part did not come back" again "$one_part"
  [ "$(pids | grep -v "^$one_part ")" = "$(grep -v "^$one_part " <<<"$before")" ] || fail "$one_part took another part with it"
done
until_ 30 "notes does not answer" curl -fsS -m 2 "$notes/notes"
say "each part killed: it came back alone"
perl -pe 's/"ready": \{ "port": 5432 \}/"ready": { "port": 5433 }/; s/"stopSeconds": 60/"stopSeconds": 61/' "$here/e2e/two-apps.json" >"$work/never.json"
if a containers apply "$work/never.json" 2>"$work/never"; then fail "a part that never answers was taken"; fi
grep -q "does not answer on port 5433.*What ran before runs again" "$work/never" || fail "$(cat "$work/never")"
curl -fsS "$notes/notes" >/dev/null || fail "notes is not back"
say "a part that never answers: what ran before runs again"

# ── a folder that was picked, and nothing around it ───────────────────────
echo "picked by a person" >"$work/Picked/index.html"
if a containers place files shared "$HOME" 2>/dev/null; then fail "the home folder was shared"; fi
a containers place files shared "$work/Picked" >/dev/null
a containers apply "$here/e2e/with-a-folder.json"
curl -fsS "$(address files)/" | grep -q "picked by a person" || fail "the folder"
mkdir "$work/Another"
a containers place files another "$work/Another" >/dev/null
curl -fsS "$(address files)/" | grep -q "picked by a person" || fail "another folder took this one away"
seen=$(call "{\"podman\":{\"args\":[\"unshare\",\"sh\",\"-c\",\"find $HOME -maxdepth 2 | sort\"],\"env\":null,\"limit\":{\"secs\":20,\"nanos\":0}}}")
[ "$seen" = "{\"Ok\":\"$HOME\\n$work\\n$work/Another\\n$work/Picked\\n\"}" ] || fail "the Linux sees more of the home: $seen"
a containers apply "$here/e2e/two-apps.json" >/dev/null
say "a picked folder is served, and the Linux sees nothing around it"

# ── killed while it writes ────────────────────────────────────────────────
row=0
write() { # rows, one by one
  while [ -e "$work/writing" ]; do
    row=$((row + 1))
    add "$1$row" || true
  done
}
for i in 1 2 3; do
  touch "$work/writing"
  write "$i" &
  writer=$!
  sleep 4
  kill -9 "$(pgrep -f "$work/bin/$service-linux run")"
  t=$(now)
  sleep 0.5
  until_ 90 "the apps did not come back" curl -fsS -m 2 "$notes/notes?limit=1"
  back=$(since "$t")
  rm "$work/writing"
  wait "$writer" || true
  rows=$(kept) || fail "a row that was answered is gone"
  say "killed hard: back in $back; rows $rows"
done
# And while they start: at the first part, and once all are there.
up_() { [ "$(of "$1" "{{.State.Running}}" | xargs)" = true ]; }
for one_part in notes.db notes.web; do
  kill -9 "$(pgrep -f "$work/bin/$service-linux run")"
  sleep 1
  until_ 90 "$one_part did not start" up_ "$one_part"
done
kill -9 "$(pgrep -f "$work/bin/$service-linux run")"
sleep 1
until_ 90 "the apps did not come back" curl -fsS -m 2 "$notes/notes?limit=1"
in_order
rows=$(kept) || fail "a row that was answered is gone"
say "killed while they start: back in order; rows $rows"

# ── a copy first ──────────────────────────────────────────────────────────
# A version that destroys the database and stops: the one before has it all back.
perl -MJSON::PP -0777 -ne 'my $plan = decode_json($_);
  my $db = $plan->{apps}{notes}{runs}{db};
  $db->{image} = $plan->{apps}{web}{runs}{web}{image};
  $db->{arguments} = ["sh", "-c", "rm -rf \"\$PGDATA\"; exit 1"];
  print encode_json($plan)' "$here/e2e/two-apps.json" >"$work/ruins.json"
t=$(now)
if said=$(a containers apply "$work/ruins.json" 2>&1); then fail "a version that destroys its data runs"; fi
echo "$said" | grep -q "runs again, with everything as it was" || fail "a copy first: $said"
until_ 90 "the version before did not come back" curl -fsS -m 2 "$notes/notes?limit=1"
rows=$(kept) || fail "a row that was answered is gone"
say "a version that destroys what the app kept: all of it back in $(since "$t"); rows $rows"
kill -9 "$serving"
up_ web.web || fail "the apps need the agent to go on"
serve
until_ 30 "the front did not come back" curl -fsS -m 2 "$web/"
say "the agent killed: the apps went on"

# ── the time ──────────────────────────────────────────────────────────────
h time $(($(date +%s) * 1000 - 28800000)) >/dev/null
sleep 72
late=$(h time | field off_ms)
[ "${late#-}" -lt 1000 ] || fail "the Linux is $late ms off"
say "eight hours behind, and right again by itself"

# ── another image, and one that does not start ────────────────────────────
runs() { h state | field image | xargs basename; }
want() { plutil -extract builds.mac-arm64.digest raw "$1/pin.json" | sed s/^sha256://; }
if [ "$one" != "$two" ]; then
  pin "$two" two
  t=$(now)
  a containers check "$here/e2e/two-apps.json" >/dev/null
  until_ 90 "the apps did not come back" curl -fsS -m 2 "$notes/notes?limit=1"
  [ "$(runs)" = "$(want "$two")" ] || fail "the new image does not run"
  rows=$(kept) || fail "a row that was answered is gone"
  say "another image: apps back in $(since "$t"); rows $rows"
fi
pin "$work/www/broken" broken
t=$(now)
a containers check "$here/e2e/two-apps.json" >/dev/null || fail "no way back"
until_ 90 "the apps did not come back" curl -fsS -m 2 "$notes/notes?limit=1"
[ "$(runs)" = "$(want "$two")" ] || fail "the last image does not run"
rows=$(kept) || fail "a row that was answered is gone"
say "an image that does not start: the last one back in $(since "$t"); rows $rows"

# ── only while an app needs it ────────────────────────────────────────────
a containers apply "$here/e2e/nothing.json" >/dev/null
t=$(now)
until_ 100 "the Linux runs for nobody" off
say "no app left: the Linux stopped after $(since "$t")"
t=$(now)
a containers apply "$here/e2e/two-apps.json" >/dev/null
opens notes
rows=$(kept) || fail "a row that was answered is gone"
say "and is back with both in $(since "$t"); rows $rows"

pin "$two" two
notes=$(address notes)
memory
rows=$(kept) || fail "a row that was answered is gone"
say "after all that memory: rows $rows"

# ── off keeps, remove does not ────────────────────────────────────────────
a containers off
[ "$(cd "$linux" && find . -type f | sort | xargs)" = "./machine.json ./own/data.img" ] || fail "off left $(find "$linux")"
a containers on >/dev/null
a containers apply "$here/e2e/two-apps.json" >/dev/null
opens notes
notes=$(address notes)
rows=$(kept) || fail "a row that was answered is gone"
say "off and on again: rows $rows"
removed
echo E2E_OK
