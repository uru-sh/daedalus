#!/usr/bin/env bash
# ./dev patch <folder> [<base>]: these commits as one patch, with what the checks said about them.
#
# For whoever joins several people's work: `git apply --index <folder>/work.patch` on the base.
. dev.d/lib.sh

to="${1:-}" base="${2:-origin/main}"
[ -n "$to" ] || die "./dev patch <folder> [<base>]"
from="$(git merge-base "$base" HEAD)" || die "$base is not in this clone"
# shellcheck disable=SC2310
if checked; then ok=1; else ok=""; fi
mkdir -p "$to"
git diff --binary "$from" HEAD >"$to/work.patch"
[ -s "$to/work.patch" ] || die "nothing differs from $base"
{
  echo "base    $from"
  echo "commit  $(git rev-parse HEAD)"
  git log --reverse --format='        %h %s' "$from..HEAD"
  echo
  cat "$said"
} >"$to/check.txt"
echo "$to/work.patch and $to/check.txt"
[ -n "$ok" ] || die "the checks did not all pass; check.txt says which"
