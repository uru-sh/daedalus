#!/usr/bin/env bash
# ./dev patch <folder> [<base>]: these commits as one patch, with what the checks said about them.
#
# For whoever joins several people's work: `git apply --index <folder>/work.patch` on the base.
. dev.d/lib.sh

to="${1:-}" base="${2:-origin/main}"
[ -n "$to" ] || die "./dev patch <folder> [<base>]"
[ -z "$(git status --porcelain)" ] || die "commit first: a patch holds commits, and these files are not in one:
$(git status --short)"
from="$(git merge-base "$base" HEAD)" || die "$base is not in this clone"
mkdir -p "$to"
git diff --binary "$from" HEAD >"$to/work.patch"
[ -s "$to/work.patch" ] || die "nothing differs from $base"

tree="$(git rev-parse 'HEAD^{tree}')"
if [ ! -f "$build/checked/$tree" ]; then
  # shellcheck disable=SC2310
  bash dev.d/check.sh all || true
fi
{
  echo "base    $from"
  echo "commit  $(git rev-parse HEAD)"
  echo "files   $tree"
  git log --reverse --format='        %h %s' "$from..HEAD"
  echo
  cat "$build/checked/$tree"
} >"$to/check.txt"
echo "$to/work.patch and $to/check.txt"
grep -q '^\([1-9][0-9]*\) of \1 passed' "$build/checked/$tree" || die "the checks did not all pass; check.txt says which"
