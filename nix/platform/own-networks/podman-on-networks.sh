# shellcheck shell=bash
# podman, for a container that is on the networks of other apps: made with
# all that are there now, so it answers for each from its first moment.
# Without one of them it starts all the same (own-networks.sh joins it later).
#
# Parameters: WHO, NETWORKS (own-networks.sh), PODMAN.
if [ "${1-}" = run ]; then
  "$NETWORKS" clean || true
  mapfile -t flags < <("$NETWORKS" flags "$WHO" || true)
  shift
  set -- run "${flags[@]}" "$@"
fi
exec "$PODMAN" "$@"
