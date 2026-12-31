# What an app whose folder is gone left, but its data (../apps-gone.nix). APPS,
# HAS, USED, NETWORKS and the argument are files with a line for each: the apps
# there are, `app<TAB>cache or image<TAB>which` for what they have, the folders
# somebody uses, the networks there are, and the images somebody runs. What could not go is tried again next time.
set -uo pipefail
record=$STATE_DIRECTORY/has
kept_images=$1
failed=0

pod() {
  setpriv --reuid "$APPS_USER" --regid "$APPS_GROUP" --init-groups --inh-caps=-all \
    env -i -C / HOME="$APPS_HOME" XDG_RUNTIME_DIR="$APPS_RUN" PATH="$PATH:/run/wrappers/bin" \
    podman "$@" </dev/null
}

stays() { # the folder, why
  echo "$1 stays: $2" >&2
  return 1
}

cache() { # the app
  local dir=$ROOT/cache/$1 at
  [[ $1 =~ ^[a-zA-Z0-9][a-zA-Z0-9_-]*$ ]] || return
  [ -e "$dir" ] || [ -L "$dir" ] || return 0
  # Only the folder itself: not where a link leads, nor a disk connected in it.
  [ "$(realpath -m -- "$dir")" = "$(realpath -m -- "$ROOT")/cache/$1" ] ||
    stays "$dir" "it goes through a link" || return
  while read -r at; do
    [[ $at/ != "$dir"/* ]] || stays "$dir" "another disk is connected at $at" || return
  done < <(findmnt -rno TARGET)
  while read -r at; do
    [[ $at/ != "$dir"/* && $dir/ != "$at"/* ]] || stays "$dir" "somebody uses $at" || return
  done <"$USED"
  if ! rm -rf --one-file-system -- "$dir"; then
    failed=1
    return 1
  fi
  echo "$dir is gone"
  rmdir --ignore-fail-on-non-empty -- "$ROOT/cache"
}

image() { # its name
  local id kept
  pod image exists "$1"
  case $? in
    0) ;;
    1) return 0 ;;
    *)
      failed=1
      return 1
      ;;
  esac
  id=$(pod image inspect --format '{{.Id}}' -- "$1") || return
  while read -r kept; do
    [ "$(pod image inspect --format '{{.Id}}' -- "$kept" 2>/dev/null)" != "$id" ] || return 0
  done <"$kept_images"
  # Podman refuses one that a container has.
  pod rmi -- "$1" || return
  echo "$1 is gone"
}

# Those of apps in parts alone: a person may have made another.
networks() {
  local all net
  all=$(pod network ls --format '{{.Name}}') || return
  while read -r net; do
    [[ $net = parts-*-net ]] || continue
    ! grep -qxF -- "$net" "$NETWORKS" || continue
    # Podman refuses one that a container is on.
    pod network rm -- "$net" && echo "$net is gone"
  done <<<"$all"
  return 0
}

networks || failed=1
touch "$record"
cat "$HAS" >"$record.new"
while IFS=$'\t' read -r app what which; do
  # Those of an app that is here stay in the list: an older image of it too.
  if ! grep -qxF -- "$app" "$APPS"; then
    case $what in
      cache) cache "$app" ;;
      image) image "$which" ;;
      *) true ;;
    esac && continue
  fi
  printf '%s\t%s\t%s\n' "$app" "$what" "$which" >>"$record.new"
done <"$record"
sort -u -o "$record.new" -- "$record.new"
mv -- "$record.new" "$record"
exit "$failed"
