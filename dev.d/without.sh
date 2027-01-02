#!/usr/bin/env bash
# ./dev prove without-agent|without-pages|without-hosts: a part of the product, built without any
# app's folder and with one that nobody has heard of. When that fails, each folder alone, as far as
# the time goes, so that it says which one is needed, and by what.
#
# An app counts here once its folder has app.json (17.10 is for the others). What a folder does to
# the other folders is known in seconds, without a build: agent/plan/tests/without.rs.
. dev.d/lib.sh

case "${1:-}" in
  agent) fix="guards knowledge agent-generated" builds="guards knowledge agent-generated agent-test" ;;
  # In the containers, on GitHub too: its computers have no pnpm.
  pages) unset GITHUB_ACTIONS && fix=agent-generated builds="pages-install pages-types pages-test pages-build website-install website-types website-build" ;;
  hosts) fix="" builds="nix-check" ;;
  *) die "dev.d/without.sh agent, pages or hosts" ;;
esac

# It takes the folders out of the tree it stands in.
if git symbolic-ref -q HEAD >/dev/null || [ -n "$(git status --porcelain)" ]; then
  die "this changes the files here: ./dev prove without-$1 makes a tree for it"
fi
# In two halves: this file must not name it either.
at=nix/modules new="found""ling"
said="$(mktemp)"
line() { tr "\n" " " | sed "s/ $//"; }
# GitHub ends a proof after 180 minutes, and then nobody reads what it found.
most=$((150 * 60)) longest=0

take() { git rm -rq -- "$at/$1"; }
# The folder of the tests, with a name that no line of the repository has.
put() {
  cp -R nix/tests/folders/notes "$at/$1"
  find "$at/$1" -type f -exec sed -i "s/notes/$1/g; s/Notes/${1^}/g" {} +
  echo "# ${1^}" >"$at/$1/README.md"
  git add -- "$at/$1"
}
built() { # what was changed
  local start=$SECONDS ok=""
  echo "== $1"
  # As whoever takes one out does: what is written from the folders is written again. What it
  # could not write, the same step says below.
  # shellcheck disable=SC2086
  [ -z "$fix" ] || ./dev fix $fix | grep -E '^FAILED  ' || true
  # shellcheck disable=SC2086
  if ./dev check $builds >"$said" 2>&1; then ok=1; fi
  grep -E '^(ok |FAILED |not run )' "$said" || true
  if [ -z "$ok" ]; then
    # This tree goes away with its logs: what they say comes along.
    grep -oE '/[^ ]+\.log$' "$said" | while read -r log; do
      echo "-- $(basename "$log" .log)"
      grep -nE -A8 'panicked|^error|^ *failures:' "$log" | head -n 60 || true
      tail -n 15 "$log"
    done
  fi
  [ $((SECONDS - start)) -le "$longest" ] || longest=$((SECONDS - start))
  if [ -n "$ok" ]; then ok=WORKED; else ok=FAILED; fi
  echo "$ok   $1: $(line <<<"$builds"), $(((SECONDS - start + 59) / 60)) min"
  [ "$ok" = WORKED ]
}

folders="$(for f in "$at"/*/app.json "$at"/*/group.json; do [ ! -e "$f" ] || basename "$(dirname "$f")"; done)"
[ -n "$folders" ] || die "no app has a folder: nothing was tried"
! git grep -qi "$new" || die "$new is a word here: another name for the new one"

for f in $folders; do take "$f"; done
put "$new"
# shellcheck disable=SC2310
if built "without $(line <<<"$folders"), with one that is new"; then exit 0; fi

# Only what failed: the rest is known to need none of them.
builds="$(sed -n 's/^FAILED  \([a-z-]*\)  .*/\1/p' "$said" | sort -u)"
case "$builds" in *pages-*) builds="pages-install $builds" ;; esac
case "$builds" in *website-*) builds="website-install $builds" ;; esac
for f in "$new" $folders; do
  if [ $((SECONDS + longest)) -gt "$most" ]; then
    echo "not tried, for want of time: $f alone"
    continue
  fi
  git reset -q --hard
  if [ "$f" = "$new" ]; then put "$new" && what="with one that is new"; else take "$f" && what="without $f"; fi
  # shellcheck disable=SC2310
  built "$what" || true
done
exit 1
