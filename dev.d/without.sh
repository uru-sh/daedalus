#!/usr/bin/env bash
# ./dev prove without: the product, built without any app's folder and with one that nobody has
# heard of. When that fails, each folder alone, so that it says which one is needed, and by what.
#
# An app counts here once its folder has app.json (17.10 is for the others). What a folder does to
# the other folders is known in seconds, without a build: agent/plan/tests/without.rs.
. dev.d/lib.sh

# It takes the folders out of the tree it stands in.
if git symbolic-ref -q HEAD >/dev/null || [ -n "$(git status --porcelain)" ]; then
  die "this changes the files here: ./dev prove without makes a tree for it"
fi
# In two halves: this file must not name it either.
at=nix/modules new="found""ling"
said="$(mktemp)"
builds="guards knowledge agent-generated agent-test
  pages-install pages-types pages-test pages-build website-install website-types website-build nix-check"

take() { git rm -rq -- "$at/$1"; }
# The folder of the tests, with a name that no line of the repository has.
put() {
  cp -R nix/tests/folders/notes "$at/$1"
  find "$at/$1" -type f -exec sed -i "s/notes/$1/g; s/Notes/${1^}/g" {} +
  echo "# ${1^}" >"$at/$1/README.md"
  git add -- "$at/$1"
}
built() { # what was changed
  echo "== $1"
  # As whoever takes one out does: what is written from the folders is written again.
  ./dev fix guards knowledge agent-generated >/dev/null || true
  # shellcheck disable=SC2086
  if ./dev check $builds | tee "$said"; then echo "ok       $1"; else
    # This tree goes away with its logs: what they say comes along.
    grep -oE '/[^ ]+\.log$' "$said" | while read -r log; do
      grep -nE -A8 'panicked|^error|^ *failures:' "$log" | head -n 60 || true
    done
    echo "FAILED   $1"
    return 1
  fi
}

folders="$(for f in "$at"/*/app.json "$at"/*/group.json; do [ ! -e "$f" ] || basename "$(dirname "$f")"; done)"
[ -n "$folders" ] || die "no app has a folder: nothing was tried"
! git grep -qi "$new" || die "$new is a word here: another name for the new one"

for f in $folders; do take "$f"; done
put "$new"
# shellcheck disable=SC2310
if built "without $(tr '\n' ' ' <<<"$folders"), with one that is new"; then exit 0; fi

for f in $folders; do
  git reset -q --hard
  take "$f"
  # shellcheck disable=SC2310
  built "without $f" || true
done
git reset -q --hard
put "$new"
# shellcheck disable=SC2310
built "with one that is new" || true
exit 1
