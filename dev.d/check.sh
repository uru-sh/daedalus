#!/usr/bin/env bash
# ./dev check [fast|all|<step or set>...], and with DEV_FIX ./dev fix [<step or set>...].
#
# The steps of a set run one after the other, since they build in the same folder. Sets run side
# by side. A step passed if its command ended with 0, and in no other way.
. dev.d/lib.sh

if [ "${1:-}" = --set ]; then
  run="$2" set="$3" stopped=""
  while IFS= read -r row <&3; do
    field() { jq -r --arg f "$1" '.[$f] // ""' <<<"$row"; }
    name="$(field name)" log="$run/$(field name).log" said=ok
    if [ -n "$stopped" ]; then
      printf 'not run\t%s\t0\n' "$name" >>"$run/result"
      echo "not run  $name, because of $stopped"
      continue
    fi
    # It uses what a step of an earlier set makes: wait for that one's word, if it runs too.
    after="$(field after)"
    if [ -n "$after" ] && jq -e --arg n "$after" 'any(.[]; .name == $n)' "$run/steps.json" >/dev/null; then
      for _ in $(seq 1800); do if grep -q "	$after	" "$run/result"; then break; fi; sleep 1; done
    fi
    where="$(where "$(field needs)")"
    # A nix build may read whole hosts, which takes up to 13 GB: one at a time on a computer.
    # (bash 3.2 calls an empty list unset: hence the + below.)
    turn=(); if [ "$(field alone)" = true ] && command -v flock >/dev/null; then turn=(flock "$cache/nix.lock"); fi
    step() { if [ "$where" = here ]; then ${turn[@]+"${turn[@]}"} bash -euo pipefail -c "$(field run)"; else contained "$where" "$set" "$(field run)"; fi; }
    start=$SECONDS
    if [ -n "${GITHUB_ACTIONS:-}" ]; then
      echo "::group::$name"
      # shellcheck disable=SC2310
      step </dev/null 2>&1 | tee "$log" || said=FAILED
      echo "::endgroup::"
    else
      # shellcheck disable=SC2310
      step </dev/null >"$log" 2>&1 || said=FAILED
    fi
    printf '%s\t%s\t%s\n' "$said" "$name" "$((SECONDS - start))" >>"$run/result"
    printf '%-7s  %s  %s s\n' "$said" "$name" "$((SECONDS - start))"
    if [ "$said" = FAILED ] && [ "$(field stop)" = true ]; then stopped="$name"; fi
  done 3< <(jq -c --arg s "$set" '.[] | select(.set == $s)' "$run/steps.json")
  exit 0
fi

fix="${DEV_FIX:-}"
if [ $# -eq 0 ]; then if [ -n "$fix" ]; then set -- all; else set -- fast; fi; fi
for word; do
  jq -e --arg w "$word" 'any(.[]; $w == .name or $w == .set) or ($w | IN("fast", "all"))' dev.d/steps.json >/dev/null ||
    die "no step or set is called \"$word\". They are: $(jq -r '[.[].set] | unique | join(" ")' dev.d/steps.json), and the names in dev.d/steps.json"
done
run="$build/runs/$(date +%Y-%m-%d-%H%M%S)-$$"
mkdir -p "$run"
# What was asked for; `asked` steps only by name.
jq --arg fix "$fix" '
  map(select(any(.name, .set; IN($ARGS.positional[]))
    or (.when == "fast" and ($ARGS.positional | any(IN("fast", "all"))))
    or (.when == "all" and ($ARGS.positional | index("all") != null))))
  | if $fix == "" then . else map(select(.fix) | .run = .fix) end' dev.d/steps.json --args "$@" >"$run/asked.json"
jq --arg os "$os" 'map(select(.on // ["linux"] | index($os)))' "$run/asked.json" >"$run/steps.json"
asked="$(jq length "$run/steps.json")"
for what in $(jq -r '[.[].needs] | unique[]' "$run/steps.json"); do
  where="$(where "$what")"
  [ "$where" = here ] || make_image "$where"
done

: >"$run/result"
jq -r 'reduce .[].set as $s ([]; if index($s) then . else . + [$s] end) | .[]' "$run/steps.json" |
  xargs -P "$jobs" -n 1 bash dev.d/check.sh --set "$run" || true

passed="$(grep -c '^ok' "$run/result" || true)"
{
  jq -r --slurpfile here "$run/steps.json" '(. - $here[0])[] | "elsewhere  \(.name) (needs \(.on // ["linux"] | join(" or ")); GitHub runs it)"' "$run/asked.json"
  echo "$passed of $asked passed"
  grep '^not run' "$run/result" | cut -f1,2 || true
  { grep '^FAILED' "$run/result" || true; } | cut -f2 | while read -r name; do
    echo "FAILED  $name  $run/$name.log"
    if [ -z "$fix" ] && jq -e --arg n "$name" 'any(.[]; .name == $n and .fix)' "$run/steps.json" >/dev/null; then
      echo "        ./dev fix $name  may put it right"
    fi
  done
} | tee "$run/summary"

# What ./dev patch and ./dev release ask: whether these very files passed everything.
if [ "$*" = all ] && [ -z "$fix" ] && [ -z "$(git status --porcelain)" ]; then
  mkdir -p "$build/checked"
  cp "$run/summary" "$build/checked/$(git rev-parse 'HEAD^{tree}')"
fi
# Every step has to have said so: one that never ran is not one that passed.
[ "$asked" -gt 0 ] && [ "$passed" = "$asked" ]
