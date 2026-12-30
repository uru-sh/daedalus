#!/usr/bin/env bash
# What is new in Daedalus, in one place (agent/notes/README.md). The release page and every
# computer say it from here.
#
#   notes.sh check             every note is one that can be shown
#   notes.sh gather <build>    those of agent/notes/next become agent/notes/<build>.json
#   notes.sh short <build>     what travels in about.json; null for a build without notes
#   notes.sh page <build>      the release page's text; there must be some
set -euo pipefail
cd "$(dirname "$0")/.."
at=agent/notes
bad() { echo "$*" >&2; exit 1; }

# about.json is read up to 4 KB: four notes, and what comes before an update, are always under it.
RULE='
  def one: (keys == ["kind", "text"]) and (.kind | IN("before", "new", "fixed"))
    and (.text | type == "string" and length <= 160 and test("^[^\\s].*[.]$") and (contains("\n") | not));'

next() { [ ! -d "$at/next" ] || find "$at/next" -name '*.json' | sort; }

check() {
  local f before
  while read -r f; do
    [ -z "$f" ] || jq -e "$RULE one" "$f" >/dev/null || bad "$f: not a note as agent/notes/README.md says"
  done <<<"$(next)"
  before="$(next | xargs -r cat | jq -s 'map(select(.kind == "before")) | length')"
  [ "$before" -le 4 ] || bad "$before notes to read before an update. Four fit: make them fewer"
}

case "${1:-} ${2:-}" in
'check ') check ;;
'gather '?*)
  check
  [ -n "$(next)" ] || bad "nothing says what is new: write it in $at/next first ($at/README.md)"
  next | xargs cat | jq -s 'sort_by(.kind as $k | ["before", "new", "fixed"] | index($k))' >"$at/$2.json"
  next | xargs rm
  ;;
'short '?*)
  [ -f "$at/$2.json" ] || { echo null; exit 0; }
  jq -c --arg all "https://github.com/$(jq -r .repo agent/names/names.json)/releases/tag/agent-v$2" '
    map(select(.kind == "before").text) as $before | map(select(.kind != "before").text) as $new
    | {before: $before, new: $new[:4], of: ($new | length), all: $all}' "$at/$2.json"
  ;;
'page '?*)
  [ -f "$at/$2.json" ] || bad "$at/$2.json is not there: ./dev release writes it"
  jq -r '. as $all | {before: "Before you update", new: "New", fixed: "Fixed"} | to_entries[]
    | .key as $kind | [$all[] | select(.kind == $kind) | "- \(.text)"]
      as $lines | select($lines != []) | "## \(.value)\n\n\($lines | join("\n"))\n"' "$at/$2.json"
  ;;
*) bad "usage: notes.sh check | gather <build> | short <build> | page <build>" ;;
esac
