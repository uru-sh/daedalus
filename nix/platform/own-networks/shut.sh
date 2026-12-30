# shellcheck shell=bash
# Nothing from outside gets into a closed network. Podman gives it no way out,
# and still carries a datagram of another network in: the second rule drops
# it. What this side says itself, a visit or a name, passes by the first.
#
# Runs INSIDE the rootless network namespace, in one entry (isolation-guard.sh
# says why). Parameters: LIST.
want=$(
  echo "1712: from all iif lo lookup main"
  awk '$1 == "net" && $3 != "-" { print "1713: from all to " $3 " unreachable" }' "$LIST" | sort -u
)
have=$(ip rule list | awk '$1 == "1712:" || $1 == "1713:" { $1 = $1; print }' | sort -u)
while read -r at rule; do
  [ -n "$at" ] || continue
  # shellcheck disable=SC2086 # words
  grep -qxF -- "$at $rule" <<<"$want" || ip rule del pref "${at%:}" $rule
done <<<"$have"
while read -r at rule; do
  # shellcheck disable=SC2086
  grep -qxF -- "$at $rule" <<<"$have" || ip rule add pref "${at%:}" $rule
done <<<"$want"
