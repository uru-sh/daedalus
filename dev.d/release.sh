#!/usr/bin/env bash
# ./dev release <version> [<name>]: a release of the agent, start to end.
#
# Each part stops when it did not work, and says why. The same line again goes on from there: what
# is done is read from git and GitHub, and nothing is kept here.
#
# The tag is the release: .github/workflows/agent.yml builds, signs and publishes it with nobody
# asked. So everything is asked before it.
. dev.d/lib.sh
. dev.d/version.sh

version="${1:-}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "./dev release <version> [<name>], as 0.51.0 0.5.4. The last is $(version_now), called $(name_now)"
tag="agent-v$version"
higher() { [ "$1" != "$2" ] && [ "$(printf '%s\n' "$1" "$2" | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)" = "$1" ]; }
part() { printf '\n== %s\n' "$*"; }

[ "$(git branch --show-current)" = main ] || die "a release is made on main"
[ -z "$(git status --porcelain)" ] || die "there are changes that are not committed:
$(git status --short)"
git fetch --quiet origin main
if [ -n "$(git ls-remote origin "refs/tags/$tag")" ]; then die "$tag is there already: https://github.com/$(repo)/releases/tag/$tag"; fi

if [ ! -f "agent/notes/$version.json" ]; then
  # Asked before anything is raised.
  bash dev.d/notes.sh check || die "Put that note right, and commit it"
  ls agent/notes/next/*.json >/dev/null 2>&1 || die "nothing says what is new. Write it in agent/notes/next (agent/notes/README.md), and commit it"
fi
if [ "$(version_now)" != "$version" ]; then
  name="${2:-$(name_now | awk -F. -v OFS=. '{ $NF += 1; print }')}"
  part "Raise to $version, called $name"
  [[ "$name" =~ ^[0-9]+\.[0-9]+(\.[0-9]+)?$ ]] || die "a name is two or three numbers: $name"
  higher "$version" "$(version_now)" || die "$version is not after $(version_now)"
  higher "$name" "$(name_now)" || die "$name is not after $(name_now)"
  git merge-base --is-ancestor origin/main HEAD || die "GitHub has commits that are not here: git pull --rebase"
  version_write "$version" "$name" || die "not every file could be raised. git checkout . takes it back"
fi
if [ ! -f "agent/notes/$version.json" ]; then
  part "What is new"
  bash dev.d/notes.sh gather "$version"
  bash dev.d/notes.sh page "$version"
  git add --all agent/notes
fi
[ -z "$(git status --porcelain)" ] || git commit --quiet --all --message "Build $version, called $(name_now)"
commit="$(git rev-parse HEAD)"

part "Check $(git log -1 --format='%h %s')"
checked || die "Commit what puts it right, and run this again"

if ! git merge-base --is-ancestor HEAD origin/main; then
  part "Push"
  git push origin HEAD:main || die "GitHub has commits that are not here: git pull --rebase, and run this again"
fi

part "Prove"
bash dev.d/prove.sh --ready 2>/dev/null || bash dev.d/prove.sh release

part "Wait for GitHub's checks of ${commit:0:8}"
tries=0
while :; do
  runs="$(gh api --method GET "repos/$(repo)/actions/runs" -f head_sha="$commit" -f event=push -F per_page=100 \
    --jq '.workflow_runs[] | [.path, (.conclusion // "running"), .html_url] | @tsv')"
  bad="$(awk -F '\t' '$2 != "running" && $2 != "success" && $2 != "skipped" { print $2 ": " $3 }' <<<"$runs")"
  [ -z "$bad" ] || die "$bad
Put it right. If a newer push stopped it (cancelled), gh run rerun <the number at the end of the address>"
  if grep -q '/agent\.yml	success	' <<<"$runs" && ! grep -q '	running	' <<<"$runs"; then break; fi
  tries=$((tries + 1))
  if [ "$tries" -gt 10 ] && ! grep -q '/agent\.yml	' <<<"$runs"; then
    die "GitHub never started the Agent workflow for $commit. A release is a commit that changes agent/"
  fi
  [ "$tries" -lt 360 ] || die "still running after three hours: https://github.com/$(repo)/commit/$commit"
  sleep "${DEV_POLL:-30}"
done
awk -F '\t' '{ print $2, $3 }' <<<"$runs"

part "Tag $tag"
git tag "$tag" "$commit"
git push origin "refs/tags/$tag"
echo "GitHub builds, signs and publishes it now: https://github.com/$(repo)/actions"
