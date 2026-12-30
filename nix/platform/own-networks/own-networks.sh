# shellcheck shell=bash
# The networks of the apps, while containers run. LIST has a line for each:
#   net  <network> <subnet or ->              one that is made for an app
#   join <network> <container> <address or -> <name,name or ->
# It is at one path, so no unit changes when an app comes or goes.
#
#   joined NETWORK      whoever has to be on it and runs is put on it
#   joins CONTAINER     it is put on each of its networks that is there
#   clean               the networks no app has any more go; all of them
#                       where there is no list
#   shut                nothing from outside gets into a closed network
#
# Nobody is ever taken off a network: that cuts every open connection a
# container has, on its other networks too. It is off at its next start.
#
# Parameters: LIST, PODMAN, SHUT (shut.sh), LOCK (a file).

# "true", if it runs, and the networks it is on, each between two spaces.
looks() {
  # shellcheck disable=SC2016  # podman reads the template, not the shell
  "$PODMAN" container inspect --format \
    '{{.State.Running}}{{range $n, $_ := .NetworkSettings.Networks}} {{$n}}{{end}} ' "$1" 2>/dev/null
}

case "$1" in
joined | joins)
  failed=0
  there=$'\n'$("$PODMAN" network ls --format '{{.Name}}')$'\n'
  while read -r what net who address names; do
    [ "$what" = join ] && [[ "$2" = "$net" || "$2" = "$who" ]] || continue
    [[ "$there" = *$'\n'"$net"$'\n'* ]] || continue
    now=$(looks "$who") || continue
    [[ "$now" = true* && "$now" != *" $net "* ]] || continue
    words=()
    [ "$address" = - ] || words+=(--ip "$address")
    [ "$names" = - ] || for name in ${names//,/ }; do words+=(--alias "$name"); done
    # Two may do this at once: it is on it then, which is what is asked.
    "$PODMAN" network connect "${words[@]}" "$net" "$who" || [[ "$(looks "$who")" = *" $net "* ]] || {
      echo "$who is not on $net" >&2
      failed=1
    }
  done <"$LIST"
  exit "$failed"
  ;;
clean)
  "$PODMAN" network ls --filter label=daedalus.own --format '{{.Name}}' | while read -r net; do
    grep -qsF -- "net $net " "$LIST" ||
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
