#!/usr/bin/env bash
# sign.sh LIST OUT KEY.pem [KEY.pem…]: the list of tested versions as it
# travels (agent/pins/README.md), from now on and good for ninety days. With two
# keys it has both signatures, for while one takes over from the other.
#
# By hand and in .github/workflows/tested-list.yml alike.
set -euo pipefail
[ $# -ge 3 ] || { echo "usage: sign.sh LIST OUT KEY.pem [KEY.pem…]" >&2; exit 2; }
list=$1 out=$2
shift 2
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

jq -Sc --argjson now "${SIGN_NOW:-$(date +%s)}" '
  if .format != 1 then error("this signs format 1") else . end
  | .made = ($now | todate) | .until = ($now + 90 * 86400 | strftime("%Y-%m-%d"))' "$list" >"$work/list"
{ printf 'daedalus tested list v1\0'; cat "$work/list"; } >"$work/what"
for key; do
  openssl pkeyutl -sign -rawin -inkey "$key" -in "$work/what" -out "$work/signature"
  od -An -v -tx1 "$work/signature" | tr -d ' \n'
  echo
done >"$work/signed"
{ echo; cat "$work/list"; } >>"$work/signed"
cp "$work/signed" "$out"
