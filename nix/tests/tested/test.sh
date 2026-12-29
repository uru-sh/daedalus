# nix/tested/prove.sh against a lock, a podman and registries made up here.
set -euo pipefail
export HOME=$PWD GIT_CONFIG_GLOBAL=$PWD/gitconfig WEB=$PWD/web
git config --global user.name t && git config --global user.email t@t
git config --global init.defaultBranch main
mkdir -p bin web config/site engine/nix/tested engine/nix/modules/{notes,films,old} engine/agent/src/controller/home
for c in curl podman; do printf '#!%s\n' "$BASH" >bin/$c && chmod +x bin/$c; done
cat "$CURL" >>bin/curl
cp "$NOTES" engine/nix/tested/notes.jq
echo 'cat "$WEB/running"' >>bin/podman
export PATH=$PWD/bin:$PATH

die() { echo "FAIL: $*" >&2; exit 1; }
is() { [ "$(jq -c "$1" "$list")" = "$2" ] || die "$1 is $(jq -c "$1" "$list"), not $2"; }
d() { printf "sha256:%064d" "$1"; }
prove() { PROVE_NOW=$now bash -euo pipefail "$PROVE" config engine >said 2>&1; }
# lock TIME JQ: a commit of the lock, changed so.
lock() {
  jq "$2" config/site/images.lock.json >l && mv l config/site/images.lock.json
  git -C config add -A
  GIT_COMMITTER_DATE="$1 +0000" git -C config commit -qm x
}
pin() { echo ".images[\"$1\"] = {repository: \"$2\", tag: \"$3\", digest: \"$4\"}"; }
# image REPOSITORY DIGEST ARCH...: a list, and an image of 2.5 MB for each.
# `built` is what the list of tested versions says of one.
image() {
  local at=web/${1%%/*}/v2/${1#*/}/manifests list='{"manifests":[{"digest":"sha256:sig","platform":{"os":"unknown","architecture":"unknown"}}' n=0 a
  mkdir -p "$at"
  for a in "${@:3}"; do
    n=$((n + 1))
    list+=",{\"digest\":\"$2-$a\",\"platform\":{\"os\":\"linux\",\"architecture\":\"$a\"}}"
    echo '{"config":{"size":1000},"layers":[{"size":2000000},{"size":499000}]}' >"$at/$2-$a"
  done
  echo "$list]}" >"$at/$2"
}
built() { echo "{\"digest\":\"$1\",\"size\":2500000}"; }
list=engine/nix/tested/list.json
now=2000000000 day=86400
old=$((now - 9 * day))

# Two that no server proves, and one whose module is gone.
chat='{"builds":{},"from":"ghcr.io/c/chat:v5","version":"5"}'
linux='{"builds":{},"from":"https://example.org/linux.tar.xz","version":"3"}'
echo "{\"format\":1,\"made\":\"2020-01-01T00:00:00Z\",\"until\":\"2020-03-31\",\"things\":{
  \"chat\":$chat,\"mac-linux\":$linux,\"gone\":{\"builds\":{},\"from\":\"ghcr.io/c/gone:1\",\"version\":\"1\"}}}" >$list
jq -n '{apps: [{id: "notes"}, {id: "chat", onServer: "talk"}]}' >engine/agent/src/controller/home/starters.json
echo '{"id":"notes","components":{"web":{"pin":"notes","repository":"docker.io/a/notes"},"db":{"build":"x"}}}' >engine/nix/modules/notes/module.json
echo '{"id":"films","components":{"web":{"pin":"films","repository":"ghcr.io/b/films"},"side":{"pin":"side"}}}' >engine/nix/modules/films/module.json
echo '{"id":"old"}' >engine/nix/modules/old/module.json
# An app that is a folder, and one with a program beside it in a group.
cp -r --no-preserve=mode "$APPS"/* engine/nix/modules/
git init -q config
echo '{"images":{}}' >config/site/images.lock.json
lock $old "$(pin notes docker.io/a/notes 1.0 "$(d 1)") | $(pin films ghcr.io/b/films 7 "$(d 7)")
  | $(pin clock ghcr.io/b/clock 5 "$(d 5)") | $(pin lamp-db ghcr.io/b/db 6 "$(d 6)")
  | $(pin secret-app registry.home.example/me/secret-app 1 "$(d 9)") | $(pin side ghcr.io/me/private-side 1 "$(d 8)")"
image registry-1.docker.io/a/notes "$(d 1)" amd64 arm64 riscv64
# The tag has moved on since: the fingerprint of the lock is what counts.
image registry-1.docker.io/a/notes 1.0 amd64 arm64
image ghcr.io/b/films "$(d 7)" amd64
image ghcr.io/b/clock "$(d 5)" amd64
image ghcr.io/b/db "$(d 6)" amd64
up() { echo "$1 $((now - ${3:-7200})) Up 2 hours${2:+ ($2)}"; }
{
  up "docker.io/a/notes@$(d 1)" healthy
  up "ghcr.io/b/films:7@$(d 7)"
  up "ghcr.io/b/clock@$(d 5)"
  up "ghcr.io/b/db@$(d 6)"
  up "registry.home.example/me/secret-app@$(d 9)"
  up "ghcr.io/me/private-side@$(d 8)"
} >web/running

prove || die "$(cat said)"
is '.things | keys' '["chat","clock","films","lamp-db","mac-linux","notes"]'
is '[.made, .until]' '["2033-05-18T03:33:20Z","2033-08-16"]'
is .things.notes "{\"builds\":{\"linux-arm64\":$(built "$(d 1)-arm64"),\"linux-x64\":$(built "$(d 1)-amd64")},\"from\":\"docker.io/a/notes:1.0\",\"version\":\"1.0\"}"
is .things.films.builds "{\"linux-x64\":$(built "$(d 7)-amd64")}"
# What is only this home's is in no file, on no screen and in no request.
if grep -rE 'secret|home\.example|private|side' $list said web/asked; then die "private"; fi
grep -q '^2 more in the lock' said || die "the count"

# Again, a month later: the same bytes.
cp $list was
now=$((now + 30 * day))
prove && cmp was $list || die "a second run"
now=$((now - 30 * day))

# The next version: not on its first day, not where it does not run, not young, not sick.
lock $((now - 3600)) "$(pin notes docker.io/a/notes 2.0 "$(d 2)")"
image registry-1.docker.io/a/notes "$(d 2)" amd64 arm64
held() { prove || die "$(cat said)"; cmp was $list || die "$1"; grep -q "notes: not taken, .*$1" said || die "no word: $1"; }
up "docker.io/a/notes@$(d 2)" healthy >web/running
held 'less than a day'
now=$((now + 2 * day))
: >web/running && held 'does not run'
up "docker.io/a/notes@$(d 1)" >web/running && held 'does not run'
up "docker.io/a/notes@$(d 2)" healthy 60 >web/running && held 'less than an hour'
up "docker.io/a/notes@$(d 2)" unhealthy >web/running && held 'unhealthy'

# Half an answer of the registry is none.
up "docker.io/a/notes@$(d 2)" healthy >web/running
mv "web/registry-1.docker.io/v2/a/notes/manifests/$(d 2)-arm64" half
! prove && cmp was $list || die "half an answer"
grep -q 'did not say what 2.0 is' said || die "half an answer, no word"
mv half "web/registry-1.docker.io/v2/a/notes/manifests/$(d 2)-arm64"
prove || die "$(cat said)"
is '.things.notes | [.version, .before]' '["2.0",null]'
is .made "$(jq -n "$now | todate")"

# The server goes back, and so does the list.
lock $now "$(pin notes docker.io/a/notes 1.0 "$(d 1)")"
now=$((now + 2 * day))
up "docker.io/a/notes@$(d 1)" >web/running && prove
is .things.notes.version '"1.0"'

# The same tag of another build: built again, and once more.
for again in 1 2; do
  lock $now "$(pin notes docker.io/a/notes 1.0 "$(d 1$again)")"
  image registry-1.docker.io/a/notes "$(d 1$again)" amd64
  cp $list was
  now=$((now + 3600)) && held 'less than a day'
  now=$((now + 2 * day))
  up "docker.io/a/notes@$(d 1$again)" >web/running && prove
  is .things.notes.version "\"1.0+$again\""
done

# What was written by hand: where it may come from goes on to the next version,
# with the stop on the way. That it opens the same data does not.
stop='{"builds":{},"from":"docker.io/a/notes:0.9","version":"0.9"}'
jq ".things.notes += {data: \"same\", comesFrom: \"0.9\", before: [$stop]}" $list >l && mv l $list
lock $now "$(pin notes docker.io/a/notes v2.1 "$(d 21)")"
image registry-1.docker.io/a/notes "$(d 21)" amd64
now=$((now + 2 * day))
up "docker.io/a/notes@$(d 21)" >web/running && prove
is '.things.notes | [.version, .data, .comesFrom, .before]' "[\"2.1\",null,\"0.9\",[$stop]]"

# One image and no list: its own processor; refused when its maker has a list.
one() { echo '{"config":{"digest":"sha256:c"},"layers":[{"size":3000000}]}'; }
at=web/registry-1.docker.io/v2/a/notes
mkdir -p $at/blobs && echo '{"os":"linux","architecture":"arm64"}' >"$at/blobs/sha256:c"
lock $now "$(pin notes docker.io/a/notes 3.0 "$(d 3)")"
now=$((now + 2 * day))
up "docker.io/a/notes@$(d 3)" >web/running
one >"$at/manifests/$(d 3)"
image registry-1.docker.io/a/notes 3.0 amd64 arm64
! prove && grep -q 'has a list for all' said || die "one of a list"
one >"$at/manifests/3.0"
prove || die "$(cat said)"
is .things.notes.builds "{\"linux-arm64\":{\"digest\":\"$(d 3)\",\"size\":3000000}}"

# What is new, once the catalog names the project: the maker's own lines without
# links and commits, what to know before whole, upkeep left out. Read once.
jq '.components.web.project = "a/notes"' engine/nix/modules/notes/module.json >m && mv m engine/nix/modules/notes/module.json
mkdir -p web/api.github.com/repos/a/notes
long="The folder moves$(printf ' and moves%.0s' {1..40})"
release() { jq -n --arg tag "$1" --arg body "$2" '[
  {tag_name: "v3.0.1", body: "- Not this one", html_url: "https://github.com/a/notes/releases/3.0.1"},
  {tag_name: ("x" + $tag), prerelease: true, body: "- Nor this", html_url: "https://github.com/a/notes/releases/x"},
  {tag_name: $tag, body: $body, html_url: "https://github.com/a/notes/releases/3"}]'; }
release v3.0 "<!-- made by a machine -->
## Docker images
- \`a/notes:3.0\`

## Breaking changes
* $long

## What's Changed
* feat(web): **Search** is [faster](https://example.org/x) by @someone in https://github.com/a/notes/pull/7
* fix: open a note
  twice ([8413bfe](https://github.com/a/notes/commit/8413bfe))
  - a detail
* chore(deps): bump a thing
* Three (#12)
* Four <img src=x onerror=alert(1)>
* Five. $long

**Full Changelog**: https://github.com/a/notes/compare/v2...v3" >'web/api.github.com/repos/a/notes/releases?per_page=100'
prove || die "$(cat said)"
is .things.notes.notes "{\"all\":\"https://github.com/a/notes/releases/3\",\"before\":[\"$long\"],\"new\":[\"Search is faster\",\"Open a note twice\",\"Three\",\"Four\"],\"of\":5}"
is '.things.notes | [.version, .data]' '["3.0",null]'
rm 'web/api.github.com/repos/a/notes/releases?per_page=100' && cp $list was
prove && cmp was $list || die "read once"
# One that nobody told anything of is as good.
jq 'del(.things.notes.notes)' $list >l && mv l $list
prove && is .things.notes.notes null && grep -q 'what is new in 3.0 is not told' said || die "no notes"

# The lock names another image than the module: out. A module that left: gone.
lock $now "$(pin notes registry.home.example/me/notes 4 "$(d 4)")"
cp $list was && prove && cmp was $list && grep -q 'another image' said || die "another image"
echo '{"id":"films"}' >engine/nix/modules/films/module.json
rm engine/nix/modules/clock/app.json
prove && is '.things | keys' '["chat","lamp-db","mac-linux","notes"]'
is .things.chat "$chat"
is '.things["mac-linux"]' "$linux"
echo ok
