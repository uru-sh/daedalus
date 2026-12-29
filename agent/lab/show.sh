#!/usr/bin/env bash
# One line per case of what `lab run` printed, the broken ones first.
jq -r 'select(.case) | [(if .broken == [] then "ok" else "BROKEN" end), .case,
  (.is | del(.at) | to_entries | map(select(.value != null and .value != []) | "\(.key)=\(.value | tostring)") | join(" ")),
  (.broken | join("; "))] | @tsv' "$@" | sort
