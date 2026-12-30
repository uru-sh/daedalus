#!/usr/bin/env bash
# Paints the places again, only needed after a change in this folder: ./paint.sh [home-day ...]
# Needs `shot` (a browser with WebGL 2), jq and nix (cwebp). Writes ../places/ and ../places.json.
set -euo pipefail
here=$(dirname "$(realpath "$0")")
all=({home,homes,phone}-{dawn,day,dusk,night,storm,stormnight} {wide,tall}-{dawn,day,dusk,night})
[ $# -gt 0 ] || set -- "${all[@]}"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
webp=$(nix build --no-link --print-out-paths nixpkgs#libwebp)/bin/cwebp
export here work webp
mkdir -p "$here/../places"

# The browser has no access to this folder, so the driver carries the files with it.
{
  echo 'const FILES = {'
  (cd "$here/.." && for f in nearer.json paint/*.js paint/paint.html; do
    printf '  "/%s": "%s",\n' "$f" "$(base64 -w0 "$f")"
  done)
  echo '}'
  cat <<'JS'
import { writeFileSync } from 'node:fs'
export default async ({ page, out }) => {
  const failed = new Promise((_, no) => page.on('pageerror', no))
  await page.route('**/*', (route) => {
    const path = new URL(route.request().url()).pathname
    if (!FILES[path]) return route.fulfill({ status: 404, body: '' })
    return route.fulfill({
      body: Buffer.from(FILES[path], 'base64'),
      contentType: path.endsWith('.js') ? 'text/javascript' : path.endsWith('.json') ? 'application/json' : 'text/html',
    })
  })
  await page.goto(`http://paint.test/paint/paint.html?places=${PLACE}`)
  await Promise.race([failed, page.waitForFunction('window.PAINTED', null, { timeout: 170000 })])
  writeFileSync(`${out}/painted.json`, JSON.stringify(await page.evaluate('window.PAINTED')))
}
JS
} >"$work/driver"

one() {
  name=$1
  { echo "const PLACE = '$name'"; cat "$work/driver"; } >"$work/$name.mjs"
  log=$(shot run "$work/$name.mjs" "paint-$name" 2>&1) || true
  painted=$(grep -o '/home[^ ]*runs/[^ /]*' <<<"$log" | tail -1)/painted.json
  [ -s "$painted" ] || { echo "$log" >&2; return 1; }
  for part in light marks; do
    jq -r --arg n "$name" ".[\$n].$part" "$painted" | base64 -d >"$work/$name.$part.png"
  done
  # The brightness may lose a little: it is turned into dots anyway. What a dot is may not.
  "$webp" -quiet -m 6 -q 80 "$work/$name.light.png" -o "$here/../places/$name.light.webp"
  "$webp" -quiet -z 9 -exact "$work/$name.marks.png" -o "$here/../places/$name.marks.webp"
  jq 'map_values(.meta)' "$painted" >"$work/$name.json"
}
export -f one
printf '%s\n' "$@" | xargs -P 4 -I{} bash -euo pipefail -c 'one {}'
jq -cS -s 'add' "$here/../places.json" "$work"/*-*.json >"$work/all.json"
cp "$work/all.json" "$here/../places.json"
