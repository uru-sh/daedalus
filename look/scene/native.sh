#!/usr/bin/env bash
# The still pictures of the phone's first page and of the Watch, from the same places as every page:
#   look/scene/native.sh            after a change of the scene or of its places
# One pixel is one dot; the apps show it at two points a dot. Needs what paint/paint.sh needs.
set -euo pipefail
here=$(dirname "$(realpath "$0")")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
esbuild=$(nix build --no-link --print-out-paths nixpkgs#esbuild)/bin/esbuild
"$esbuild" "$here/scene.ts" --bundle --format=esm --log-level=error --outfile="$work/scene.js"

# name, place, hour, lamp, the part in dots, and between which of its rows it fades in
shots='[
  ["PlaceTall",  "", "tall", "day",        true,  {"x":115,"y":196,"w":240,"h":226}, [0, 62]],
  ["PlaceTall",  "dark", "tall", "night",  true,  {"x":115,"y":196,"w":240,"h":226}, [0, 40]],
  ["PlaceWide",  "", "wide", "day",        true,  {"x":620,"y":100,"w":700,"h":350}, [0, 110]],
  ["PlaceWide",  "dark", "wide", "night",  true,  {"x":620,"y":100,"w":700,"h":350}, [0, 60]],
  ["Lit",        "watch", "phone", "night",      true,  {"x":218,"y":74,"w":108,"h":80}, [0, 8]],
  ["Out",        "watch", "phone", "stormnight", false, {"x":218,"y":74,"w":108,"h":80}, [0, 8]]
]'
{
  echo "const SHOTS = $shots"
  echo "const FILES = { '/scene.js': '$(base64 -w0 "$work/scene.js")',"
  for f in "$here"/places/{tall,wide}-{day,night}.*.webp "$here"/places/phone-{night,stormnight}.*.webp; do
    printf '  "/places/%s": "%s",\n' "$(basename "$f")" "$(base64 -w0 "$f")"
  done
  cat <<'JS'
}
import { writeFileSync } from 'node:fs'
export default async ({ page, out }) => {
  await page.route('**/*', (route) => {
    const path = new URL(route.request().url()).pathname
    const body = FILES[path] ? Buffer.from(FILES[path], 'base64') : path === '/' ? '<body>' : undefined
    return route.fulfill(body === undefined ? { status: 404, body: '' } : { body,
      contentType: path.endsWith('.js') ? 'text/javascript' : path === '/' ? 'text/html' : 'image/webp' })
  })
  await page.goto('http://native.test/')
  const all = []
  for (const [name, kind, place, hour, lamp, part, top] of SHOTS)
    all.push({ name, kind, png: await page.evaluate(async (look) => {
      const { Scene } = await import('/scene.js')
      const canvas = document.body.appendChild(document.createElement('canvas'))
      const scene = await new Promise((yes, no) => {
        const s = new Scene(canvas, { ...look, computers: [true, true, true, false], still: true },
          { ready: () => yes(s), failed: no })
      })
      scene.set({}) // drawn in this turn, so that its pixels are still there to read
      const flat = document.createElement('canvas')
      flat.width = canvas.width
      flat.height = canvas.height
      const g = flat.getContext('2d')
      g.drawImage(canvas, 0, 0)
      if (look.clear) { // the Watch is black, not our night: what is night there is clear
        const all = g.getImageData(0, 0, flat.width, flat.height)
        for (let i = 0; i < all.data.length; i += 4)
          if (all.data[i] === 0x19 && all.data[i + 1] === 0x1a && all.data[i + 2] === 0x1f) all.data[i + 3] = 0
        g.putImageData(all, 0, 0)
      }
      const url = flat.toDataURL('image/png')
      scene.stop()
      canvas.remove()
      return url.split(',')[1]
    }, { place, hour, lamp, part, fade: { top }, clear: kind === 'watch' }) })
  writeFileSync(`${out}/native.json`, JSON.stringify(all))
}
JS
} >"$work/native.mjs"
log=$(shot run "$work/native.mjs" native 2>&1) || true
made=$(grep -o '/home[^ ]*runs/[^ /]*' <<<"$log" | tail -1)/native.json
[ -s "$made" ] || { echo "$log" >&2; exit 1; }

ios=$here/../../ios
jq -r '.[] | [.name, .kind, .png] | join(" ")' "$made" | sed 's/  / - /' | while read -r name kind png; do
  app=Daedalus
  [ "$kind" != watch ] || app=DaedalusWatch
  set="$ios/$app/Assets.xcassets/$name.imageset"
  mkdir -p "$set"
  file=$name.png
  [ "$kind" != dark ] || file=$name-dark.png
  base64 -d <<<"$png" >"$set/$file"
  jq -n --arg n "$name" --arg kind "$kind" '{
    images: ([{filename: "\($n).png", idiom: "universal"}]
      + if $kind == "watch" then [] else
        [{appearances: [{appearance: "luminosity", value: "dark"}], filename: "\($n)-dark.png", idiom: "universal"}] end),
    info: {author: "xcode", version: 1}, properties: {"preserves-vector-representation": false}}
    | del(.properties)' >"$set/Contents.json"
done
