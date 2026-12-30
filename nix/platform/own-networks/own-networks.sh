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
#   refused NETWORK     waits until the door refuses visits from it, and fails if
#                       the door is there and does not
#   shut                nothing from outside gets into a closed network
#
# Nobody is ever taken off a network: that cuts every open connection a
# container has, on its other networks too. It is off at its next start.
#
# Parameters: LIST, PODMAN, SHUT (shut.sh), LOCK (a file), CURL, LIMIT (how many
# times the door is asked, twice a second).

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
refused)
  range=''
  while read -r what net who address _; do
    [ "$net" = "$2" ] || continue
    # Its rule refuses the name `10.1.2.0` to anybody, so that this can be asked.
    [ "$what" = join ] || range=${who%/*}
    # The door is the one that has a place of its own there.
    [[ "$what" = join && "$address" != - ]] || continue
    for ((i = 0; i < LIMIT; i++)); do
      now=$(looks "$who") || now=
      # One that is not there yet reads its rules before it serves a page. It is
      # waited for as long, and then keeps no app from starting.
      [[ "$now" = true* && "$now" = *" $net "* ]] || now=
      # The tunnel's port: plain, and never sent on to another.
      [ -z "$now" ] || [ "$("$PODMAN" unshare --rootless-netns "$CURL" -s -m 3 -o /dev/null \
        -w '%{http_code}' -H "Host: $range" "http://$address:8888/")" != 403 ] || exit 0
      sleep 0.5
    done
    [ -z "$now" ] || {
      echo "not started: it says it needs no internet, and $who would still give it every page of the home. The rule for $net is not loaded" >&2
      exit 1
    }
  done <"$LIST"
  ;;
shut)
  # One at a time: apps start together.
  exec 9>"$LOCK"
  flock -w 60 9
  "$PODMAN" unshare --rootless-netns "$SHUT"
  ;;
*) exit 2 ;;
esac
