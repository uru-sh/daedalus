#!/usr/bin/env bash
# ./dev prove: the tests in whole virtual computers, one at a time (nix/tests/proofs.json).
#
#   ./dev prove                           the list, and when each last worked
#   ./dev prove <name>...|due|release     run them on this commit, and tell GitHub on the commit
#   ./dev prove --by-hand <name>          one that takes a person: do the steps, say how it went
#   ./dev prove --list due|release        their names alone
#   ./dev prove --ready                   whether all that a release waits for worked on this commit
#
#   --commit <commit>   another one than HEAD
#   --here              tell nobody: for a commit that is not on GitHub
#
# The commit is tested, never the files beside it: what is not committed is not there. Asked again
# about the same commit, nix knows the answer and runs nothing.
. dev.d/lib.sh
list=nix/tests/proofs.json

commit=HEAD here="" mode=run names=()
while [ $# -gt 0 ]; do
  case "$1" in
    --commit) commit="${2:?which commit}" && shift ;;
    --here) here=1 ;;
    --by-hand | --list | --ready) mode="${1#--}" ;;
    -*) die "./dev prove has no $1; the first lines of dev.d/prove.sh say what it has" ;;
    *) names+=("$1") ;;
  esac
  shift
done
commit="$(git rev-parse --verify "$commit^{commit}")"
field() { jq -r --arg n "$1" --arg f "$2" '.[] | select(.name == $n) | .[$f] // ""' $list; }

# The newest word on each name in the days that count: name, state, when, what.
history() {
  local since
  since="$(jq -rn --argjson days "$(jq 'map(.days) | max' $list)" 'now - $days * 86400 | todate')"
  # shellcheck disable=SC2016 # GraphQL's own names
  gh api graphql --paginate -F owner="$(repo | cut -d/ -f1)" -F name="$(repo | cut -d/ -f2)" -F since="$since" -f query='
    query($owner: String!, $name: String!, $since: GitTimestamp!, $endCursor: String) {
      repository(owner: $owner, name: $name) { defaultBranchRef { target { ... on Commit {
        history(first: 100, since: $since, after: $endCursor) {
          pageInfo { hasNextPage endCursor }
          nodes { status { contexts { context state createdAt description } } }
        } } } } } }' \
    --jq '.data.repository.defaultBranchRef.target.history.nodes[].status.contexts[]? | select(.context | startswith("proof/"))' |
    jq -rs 'group_by(.context)[] | (map(select(.state == "SUCCESS")) | max_by(.createdAt)) as $ok | max_by(.createdAt) as $last
      | [(.[0].context | ltrimstr("proof/")), ($last.state | ascii_downcase), ($ok.createdAt // "never"), ($last.description // "")] | @tsv'
}

table() {
  history >"$build/history" || die "GitHub did not say what was proven"
  jq -r --rawfile said "$build/history" '
    ($said | split("\n") | map(split("\t") | select(length > 1)) | map({key: .[0], value: .}) | from_entries) as $s
    | .[] | ($s[.name][2] // "never") as $at
    | (if $at == "never" then null else ((now - ($at | fromdate)) / 86400 | floor) end) as $age
    | [.name, (if $age == null then "never" else "\($age) days ago" end), "\(.days) days",
       (if $age == null or $age >= .days then "due" else "-" end),
       (if .release then "release" elif .byHand then "by hand" else "-" end), ($s[.name][1] // "-")] | @tsv' $list
}

tell() { # name state words
  [ -z "$here" ] || return 0
  local more=()
  [ -z "${GITHUB_RUN_ID:-}" ] || more=(-f "target_url=https://github.com/$(repo)/actions/runs/$GITHUB_RUN_ID")
  gh api --silent --method POST "repos/$(repo)/statuses/$commit" "${more[@]+"${more[@]}"}" \
    -f context="proof/$1" -f state="$2" -f description="$(printf %s "$3" | cut -c1-140)" ||
    die "GitHub did not take the result. Is $commit pushed? --here tests without telling."
}

told=""
trap '[ -z "$told" ] || tell "$told" error "Stopped before the end"' EXIT

one() { # name
  local name="$1" log="$build/proofs/$1.log" run says said ok="" start=$SECONDS test tree="$build/proofs/$1"
  run="$(field "$name" run)" says="$(field "$name" says)" test="git+file://$PWD?rev=$commit&shallow=1#vmtest-$1"
  mkdir -p "$build/proofs"
  tell "$name" pending "Running"
  told="$name"
  echo "$name  $log"
  if [ -n "$run" ]; then
    git worktree remove --force "$tree" 2>/dev/null || true
    git worktree add --quiet --detach "$tree" "$commit"
    # shellcheck disable=SC2086 # a script, and its word
    if (cd "$tree" && bash $run) >"$log" 2>&1 </dev/null; then ok=1; fi
    git worktree remove --force "$tree"
  elif nix build --no-link -L "$test" >"$log" 2>&1 </dev/null; then
    ok=1
    # What an earlier run said, when nix had the answer.
    nix log "$test" >>"$log" 2>/dev/null || true
  fi
  said=""
  [ -z "$says" ] || said="$(grep -oE "$says" "$log" | tail -n 1 || true)"
  told=""
  if [ -n "$ok" ]; then
    tell "$name" success "${said:-Worked, in $((SECONDS - start)) s}"
    echo "ok       $name  $((SECONDS - start)) s  $said"
  else
    tell "$name" failure "${said:+The last that worked: $said}"
    echo "FAILED   $name  $((SECONDS - start)) s  ${said:+the last that worked: $said}"
    return 1
  fi
}

by_hand() { # name
  local who answer went
  if [ -n "$here" ]; then who="$(git config user.name)"; else who="$(gh api user --jq .login)"; fi
  echo "$1, with $(git log -1 --format='%h %s' "$commit"):"
  jq -r --arg n "$1" '.[] | select(.name == $n) | .byHand | to_entries[] | "  \(.key + 1). \(.value)"' $list
  read -r -p "Did every step work? [yes/no] " answer || die "nobody answered; nothing is written"
  case "$answer" in
    y | yes) tell "$1" success "$who, by hand on $(date +%Y-%m-%d): every step" && echo "ok       $1  $who, $(date +%Y-%m-%d)" ;;
    n | no)
      read -r -p "Which did not, and what did you see? " went || die "nobody answered; nothing is written"
      tell "$1" failure "$who, by hand on $(date +%Y-%m-%d): $went"
      die "FAILED   $1  $went"
      ;;
    *) die "yes or no; nothing is written" ;;
  esac
}

ready() {
  local said missing=0 name
  said="$(gh api --paginate "repos/$(repo)/commits/$commit/statuses?per_page=100" --jq '.[] | [.context, .state, .description] | @tsv')"
  for name in $(jq -r '.[] | select(.release) | .name' $list); do
    # The newest comes first.
    line="$(grep "^proof/$name	" <<<"$said" | head -n 1 | cut -f2- | tr '\t' ' ' || true)"
    echo "$name: ${line:-not run}"
    [[ "$line" = success* ]] || missing=1
  done
  [ "$missing" = 0 ] || die "a release waits for these on $commit: ./dev prove release"
}

if [ "$mode" = ready ]; then ready && exit 0; fi
if [ "$mode" = run ] && [ ${#names[@]} -eq 0 ]; then
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' name worked may-be now kind last | cat - <(table) | column -t -s "$(printf '\t')"
  exit 0
fi

want=()
for name in "${names[@]+"${names[@]}"}"; do
  case "$name" in
    release) found="$(jq -r '.[] | select(.release) | .name' $list)" ;;
    due)
      rows="$(table)"
      found="$(awk -F '\t' '$4 == "due" && $5 != "by hand" { print $1 }' <<<"$rows")"
      ;;
    *)
      [ -n "$(field "$name" name)" ] || die "no proof is called \"$name\"; ./dev prove lists them"
      found="$name"
      ;;
  esac
  for f in $found; do want+=("$f"); done
done
if [ "$mode" = list ]; then
  [ ${#want[@]} -eq 0 ] || printf '%s\n' "${want[@]}"
  exit 0
fi

failed=()
for name in "${want[@]+"${want[@]}"}"; do
  if [ "$mode" = by-hand ]; then
    [ -n "$(field "$name" byHand)" ] || die "$name needs no person: ./dev prove $name"
    by_hand "$name"
  else
    [ -z "$(field "$name" byHand)" ] || die "$name takes a person: ./dev prove --by-hand $name"
    # shellcheck disable=SC2310
    one "$name" || failed+=("$name")
  fi
done
[ ${#failed[@]} -eq 0 ] || die "$(printf 'FAILED  %s\n' "${failed[@]}" | sed "s|FAILED  \(.*\)|&  $build/proofs/\1.log|")"
