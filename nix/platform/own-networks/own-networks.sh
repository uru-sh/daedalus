# shellcheck shell=bash
# The networks of the apps, while containers run. LIST has a line for each:
#   net  <network> <subnet or ->              one that is made for an app
#   join <network> <container> <address or -> <name,name or ->
# It is at one path, so no unit changes when an app comes or goes.
#
#   joined NETWORK      whoever has to be on it and runs is put on it
#   joins CONTAINER     it is put on each network it is not on yet
#   flags CONTAINER     the same as words for `podman run`, one to a line
#   clean               the networks no app has any more go
#   shut                nothing from outside gets into a closed network
#
# Nobody is ever taken off a network: that cuts every open connection a
# container has, on its other networks too. It is off at its next start.
#
# Parameters: LIST, PODMAN, SHUT (shut.sh), LOCK (a file).
runs() { [ "$("$PODMAN" container inspect --format '{{.State.Running}}' "$1" 2>/dev/null)" = true ]; }
# shellcheck disable=SC2016  # podman reads the template, not the shell
is_on() {
  "$PODMAN" container inspect --format '{{range $n, $_ := .NetworkSettings.Networks}}{{println $n}}{{end}}' "$2" |
    grep -qxF -- "$1"
}

put_on() { # NETWORK CONTAINER ADDRESS NAMES
  local words=() name
  is_on "$1" "$2" && return 0
  [ "$3" = - ] || words+=(--ip "$3")
  if [ "$4" != - ]; then
    for name in ${4//,/ }; do words+=(--alias "$name"); done
  fi
  # Two may do this at once: it is on it then, which is what is asked.
  "$PODMAN" network connect "${words[@]}" "$1" "$2" || is_on "$1" "$2"
}

case "$1" in
joined | joins)
  failed=0
  while read -r what net who address names; do
    [ "$what" = join ] || continue
    [ "$2" = "$net" ] || [ "$2" = "$who" ] || continue
    if runs "$who" && "$PODMAN" network exists "$net"; then
      put_on "$net" "$who" "$address" "$names" || failed=1
    fi
  done <"$LIST"
  exit "$failed"
  ;;
flags)
  there=$("$PODMAN" network ls --format '{{.Name}}')
  while read -r what net who address names; do
    [ "$what" = join ] && [ "$who" = "$2" ] || continue
    grep -qxF -- "$net" <<<"$there" || continue
    options=
    [ "$address" = - ] || options+=",ip=$address"
    [ "$names" = - ] || options+=",alias=${names//,/,alias=}"
    echo "--network=$net${options:+:${options#,}}"
  done <"$LIST"
  ;;
clean)
  "$PODMAN" network ls --filter label=daedalus.own --format '{{.Name}}' | while read -r net; do
    awk -v net="$net" '$1 == "net" && $2 == net { found = 1 } END { exit !found }' "$LIST" ||
      # One somebody is still on stays until the next time: podman says no.
      "$PODMAN" network rm "$net" >/dev/null 2>&1 || true
  done
  ;;
shut)
  # One at a time: apps start together.
  exec 9>"$LOCK"
  flock -w 60 9
  "$PODMAN" unshare --rootless-netns "$SHUT"
  ;;
*) exit 2 ;;
esac
