# prove-images CONFIG ENGINE: the versions a server has proven, written into
# the list of tested versions (list.json beside this file; its format is
# agent/pins/README.md).
#
# CONFIG is the server's configuration repository, ENGINE a checkout of this
# one. Run on the server itself, by whoever runs its containers. A version is
# proven when
#   - the committed lock has had it for a day, so it also came up after the
#     nightly restart, and
#   - a container of exactly that image has run for an hour without a stop,
#     and does not say it is unhealthy.
# What is not proven keeps the entry it had. What no server proves (a first app
# that a server has another for, the Linux of the Mac) is not looked at.
#
# Only an image the public catalog names, in a module or in an app's folder, is
# looked at, from the repository it names; of anything else in the lock only the number is said. The
# registry is asked without an account, so an image not everyone can download
# never gets in.
#
# `data`, `comesFrom` and `needs` are written by hand. A new version keeps what
# the one before said of where it may come from, and never that it opens the
# same data: that is so of one version.
#
# `notes` is what the publisher says is new, made short (notes.jq), from the
# releases of the project the catalog names. A version keeps them once they are
# read; one without them is asked for again, and is as good.
DAY=86400 HOUR=3600 GOOD_FOR=90
[ $# -eq 2 ] || { echo "usage: prove-images CONFIG ENGINE" >&2; exit 2; }
config=$1 engine=$2
list=$engine/nix/tested/list.json
now=${PROVE_NOW:-$(date +%s)}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failed=0

git -C "$config" show HEAD:site/images.lock.json >"$work/lock"
# The folders of apps, and those one level below in a group.
folders=("$engine"/nix/modules/*/app.json)
for group in "$engine"/nix/modules/*/group.json; do folders+=("${group%/*}"/*/app.json); done
for file in "$engine"/nix/modules/*/module.json "${folders[@]}"; do
  [ ! -e "$file" ] || cat "$file"
done | jq -s '[.[] | .id as $id
    | ((.components // {})[] | select(.pin and .repository) | {(.pin): .repository}),
      ((.things // {}) | to_entries[]
        | {(if .key == $id then .key else "\($id)-\(.key)" end): .value.from.at})]
  | add // {}' >"$work/public"
# Where what is new is told, by pin; a first app's project is in its own file.
for file in "$engine"/nix/modules/*/module.json "${folders[@]}" "$engine"/agent/src/controller/home/*.json; do
  [ ! -e "$file" ] || cat "$file"
done | jq -s '[.[] | .id as $id
    | ((.components? // {})[] | select(.pin and .project) | {(.pin): .project}),
      ((.things? // {}) | to_entries[] | select(.value.source.kind? == "github")
        | {(if .key == $id then .key else "\($id)-\(.key)" end): .value.source.at})]
  | add // {}' >"$work/projects"
podman ps --format '{{.Image}} {{.StartedAt}} {{.Status}}' >"$work/running"
# An entry whose module or folder left the catalog goes.
jq --slurpfile p "$work/public" --slurpfile s "$engine/agent/src/controller/home/starters.json" '
  [$s[0].apps[] | select(.onServer).id] as $others
  | .things |= with_entries(select(.key as $k
      | (.value.from | startswith("https://")) or ($others | index($k))
        or (.value.from | sub(":[^:/]*$"; "")) == $p[0][$k]))' \
  "$list" >"$work/list"

# fetch HOST PATH: from the registry's own address, asking for leave as anyone may. `at` is its caller's folder.
fetch() {
  local url=https://$1/v2/$2 bearer realm rest
  local kinds='application/vnd.oci.image.index.v1+json, application/vnd.docker.distribution.manifest.list.v2+json, application/vnd.oci.image.manifest.v1+json, application/vnd.docker.distribution.manifest.v2+json'
  if [ ! -s "$at/token" ]; then
    bearer=$(curl -sS --max-time 20 -o /dev/null -D - -H "Accept: $kinds" "$url" | tr -d '\r' \
      | sed -n 's/^[Ww][Ww][Ww]-[Aa]uthenticate: Bearer //p')
    realm=$(sed -n 's/.*realm="\(https:[^"]*\)".*/\1/p' <<<"$bearer")
    if [ -n "$realm" ]; then
      rest=$(grep -oE '(service|scope)="[^"]*"' <<<"$bearer" | tr -d '"' | paste -sd '&')
      curl -fsS --max-time 20 "$realm?$rest" | jq -r '.token // .access_token' >"$at/token" || return 1
    fi
  fi
  # The token is read from a file, not from the arguments.
  sed 's/^/Authorization: Bearer /' "$at/token" 2>/dev/null >"$at/header" || :
  curl -fsSL --max-time 60 -H "Accept: $kinds" -H "@$at/header" "$url"
}

# builds REPOSITORY TAG DIGEST: {"linux-x64": {digest, size}, "linux-arm64": …}, what there is of the two.
builds() {
  local host=${1%%/*} name=${1#*/} top arch own config_blob at
  at=$(mktemp -d -p "$work")
  [ "$host" != docker.io ] || host=registry-1.docker.io
  top=$(fetch "$host" "$name/manifests/$3") || return 1
  if jq -e '.layers' <<<"$top" >/dev/null; then
    # One image and no list. Fine when its maker makes no list.
    if fetch "$host" "$name/manifests/$2" | jq -e '.manifests' >/dev/null; then
      echo "the lock has the image of one processor, and its maker has a list for all" >&2
      return 1
    fi
    config_blob=$(jq -r '.config.digest' <<<"$top")
    arch=$(fetch "$host" "$name/blobs/$config_blob" | jq -r 'select(.os == "linux").architecture') || return 1
    jq -c --arg a "$arch" --arg d "$3" "$BUILD | $BOTH" <<<"$top"
    return
  fi
  for arch in amd64 arm64; do
    own=$(jq -r --arg a "$arch" \
      'first(.manifests[] | select(.platform.os == "linux" and .platform.architecture == $a)).digest // empty' <<<"$top")
    [ -n "$own" ] || continue
    fetch "$host" "$name/manifests/$own" >"$at/own" || return 1
    jq -c --arg a "$arch" --arg d "$own" "$BUILD" "$at/own"
  done | jq -sc "add // {} | $BOTH"
}
BUILD='{(({amd64: "linux-x64", arm64: "linux-arm64"}[$a]) // "none"): {digest: $d, size: ([.layers[].size, (.config.size // 0)] | add)}}'
BOTH='del(.none) | if . == {} then error("no build for amd64 or arm64") else . end'

# not PIN WHY
not() { echo "$1: not taken, $2"; }

# unproven REPOSITORY TAG DIGEST: why it is not, if it is not.
unproven() {
  local since
  since=$(git -C "$config" log -1 --format=%ct -S"$3" HEAD -- site/images.lock.json)
  if [ $((now - since)) -lt $DAY ]; then
    echo "the lock has had $2 for less than a day"
    return
  fi
  # Podman says docker.io/a/b@sha256:…, with or without the tag.
  awk -v r="$1" -v d="$3" -v now="$now" -v hour="$HOUR" '
    index($1, r) == 1 && substr($1, length($1) - length(d) + 1) == d {
      n++; if ($0 ~ /unhealthy/) sick = 1; if (now - $2 < hour) young = 1 }
    END { print !n ? "it does not run here" : sick ? "it says it is unhealthy" : young ? "it started less than an hour ago" : "" }
  ' "$work/running"
}

while IFS=$'\t' read -r pin wanted repository tag digest; do
  if [ -z "$digest" ]; then
    not "$pin" "the lock does not have it"
  elif [ "$repository" != "$wanted" ]; then
    not "$pin" "the lock has another image than the catalog names"
  else
    why=$(unproven "$repository" "$tag" "$digest")
    had=$(jq -r --arg p "$pin" '.things[$p].from // ""' "$work/list")
    if [ -n "$why" ] && [ "$had" != "$repository:$tag" ]; then
      not "$pin" "$why"
      continue
    fi
    printf "%s\t%s\t%s\t%s\n" "$pin" "$repository" "$tag" "$why" >>"$work/asked"
    # All at once: each asks its registry several times.
    # Half an answer is none, or a build would seem to be missing.
    { builds "$repository" "$tag" "$digest" || : >"$work/$pin.builds"; } >"$work/$pin.builds" 2>"$work/$pin.why" &
  fi
done < <(jq -r --slurpfile l "$work/lock" \
  'to_entries[] | $l[0].images[.key] as $i | [.key, .value, $i.repository // "-", $i.tag // "-", $i.digest // ""] | @tsv' \
  "$work/public")
wait

touch "$work/asked"
while IFS=$'\t' read -r pin repository tag why; do
  if [ ! -s "$work/$pin.builds" ]; then
    not "$pin" "its registry did not say what $tag is"
    cat "$work/$pin.why" >&2
    failed=1
    continue
  fi
  if jq -e --arg p "$pin" --arg f "$repository:$tag" --slurpfile b "$work/$pin.builds" \
    '.things[$p] | .from == $f and .builds == $b[0]' "$work/list" >/dev/null; then
    echo "$pin: $tag, as before"
    continue
  elif [ -n "$why" ]; then
    not "$pin" "$why"
    continue
  fi
  # The same tag of another build is the same version, built again. What is no
  # longer before the version now is of no use to it.
  jq --arg p "$pin" --arg f "$repository:$tag" --arg t "$tag" --slurpfile b "$work/$pin.builds" '
    (.things[$p] // {}) as $old
    | ($old.version // "" | split("+")) as $was
    | (if $old.from == $f then "\($was[0])+\(($was[1] // "0" | tonumber) + 1)"
       else $t | capture("(?<v>[0-9].*)").v end) as $version
    | [$old.before[]? | select(.version != $version and .from != $f)] as $before
    | .things[$p] = ({version: $version, from: $f, builds: $b[0]}
        + (if $old.data == "none" then {data: "none"} else {} end)
        + ($old | with_entries(select(.key == ("comesFrom", "needs") and .value != $version)))
        + (if $before == [] then {} else {before: $before} end))
  ' "$work/list" >"$work/next" || { not "$pin" "$tag is not a version"; failed=1; continue; }
  mv "$work/next" "$work/list"
  echo "$pin: $tag, taken"
done <"$work/asked"

while IFS=$'\t' read -r pin project version; do
  number=$(grep -oE '^[0-9]+(\.[0-9]+)*' <<<"$version") || continue
  if curl -fsSL --max-time 30 "https://api.github.com/repos/$project/releases?per_page=100" >"$work/releases" \
    && jq -c --arg number "$number" -f "$engine/nix/tested/notes.jq" "$work/releases" >"$work/notes" \
    && [ -s "$work/notes" ]; then
    jq --arg p "$pin" --slurpfile n "$work/notes" '.things[$p].notes = $n[0]' "$work/list" >"$work/next"
    mv "$work/next" "$work/list"
  else
    echo "$pin: what is new in $number is not told in the releases of $project"
  fi
done < <(jq -r --slurpfile s "$work/projects" '.things | to_entries[] | select(.value.notes == null)
  | $s[0][.key] as $project | select($project) | [.key, $project, .value.version] | @tsv' "$work/list")

jq -r --slurpfile p "$work/public" '[.images | keys[] | select($p[0][.] == null)] | length
  | "\(.) more in the lock are not images of the public catalog, and stay out"' "$work/lock"
if [ "$(jq -Sc .things "$work/list")" != "$(jq -Sc .things "$list")" ]; then
  jq -S --argjson now "$now" --argjson days "$GOOD_FOR" \
    '.made = ($now | todate) | .until = ($now + $days * 86400 | strftime("%Y-%m-%d"))' "$work/list" >"$work/next"
  cat "$work/next" >"$list"
fi
exit $failed
