// Every icon and native colour from one drawing and `../tokens.css`:
//   node look/icon/make.ts           writes them
//   node look/icon/make.ts --check   says which file is not what the drawing gives
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname } from 'node:path'
import { type Drawing, drawing, INKS, type Ink } from './drawing.ts'
import { blank, type Image, ico, png, unico, unpng } from './image.ts'
import { type State, TEMPLATE, tile } from './tray.ts'

const root = new URL('../..', import.meta.url).pathname
const PHONE = 'ios/Daedalus/New.xcassets'
const WATCH = 'ios/DaedalusWatch/New.xcassets'
const AGENT = 'agent/assets/new'
const WEB = 'controller-web/new/public'

type File = Image | Image[] | string // a PNG, an .ico, a text

const rgb = (hex: string) => [1, 3, 5].map((i) => Number.parseInt(hex.slice(i, i + 2), 16))
/** What the system colours itself on a tinted Home Screen: the night in greys. */
const GREYS: Partial<Record<Ink, string>> = {
  n: '#1a1a1a',
  s: '#858585',
  g: '#b8b8b8',
  p: '#e2e2e2',
  w: '#ffffff',
}

/** `d` with `dot` pixels a dot in a square of `size`: cut when it is larger, clear around it when not.
 * `cover` is how much of a pixel is seen, 0 to 1, from the drawing's own corner. */
function draw(
  d: Drawing,
  dot: number,
  size = d.n * dot,
  inks: Partial<Record<Ink, string>> = INKS,
  cover: (x: number, y: number) => number = () => 1,
): Image {
  const image = blank(size)
  const off = Math.floor((size - d.n * dot) / 2)
  for (let y = 0; y < size; y++)
    for (let x = 0; x < size; x++) {
      const dx = x - off
      const dy = y - off
      if (dx < 0 || dy < 0 || dx >= d.n * dot || dy >= d.n * dot) continue
      const ink = d.at(Math.floor(dx / dot), Math.floor(dy / dot))
      const alpha = Math.round(cover(dx, dy) * 255)
      if (alpha) image.px.set([...rgb(inks[ink] ?? INKS[ink]), alpha], (y * size + x) * 4)
    }
  return image
}

/** One path a colour, for a page that shows it at whole multiples of its dots. */
function svg({ n, at }: Drawing): string {
  const paths: Partial<Record<Ink, string>> = {}
  for (let y = 0; y < n; y++)
    for (let x = 0, w = 1; x < n; x += w, w = 1) {
      while (x + w < n && at(x + w, y) === at(x, y)) w++
      paths[at(x, y)] = `${paths[at(x, y)] ?? ''}M${x} ${y}h${w}v1h-${w}z`
    }
  const drawn = Object.entries(paths).map(([ink, d]) => `<path fill="${INKS[ink as Ink]}" d="${d}"/>`)
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${n} ${n}" shape-rendering="crispEdges">${drawn.join('')}</svg>\n`
}

/** How much of a pixel lies in a square of `size` with round corners. */
const round = (size: number, r: number) => (x: number, y: number) => {
  let seen = 0
  for (let i = 0; i < 64; i++) {
    const out = (at: number) => Math.max(0, r - at, at - (size - r))
    if (Math.hypot(out(x + ((i % 8) + 0.5) / 8), out(y + ((i >> 3) + 0.5) / 8)) <= r) seen++
  }
  return seen / 64
}

/** The Mac's shape: 824 of 1024, and a clear edge. */
function mac(size: number): Image {
  if (size === 16) {
    const d = drawing(16) // its own frame is the clear edge
    const inner = { n: 14, at: (x: number, y: number) => d.at(x + 1, y + 1) }
    return draw(inner, 1, 16, INKS, round(14, 3.1))
  }
  const [n, dot] = ({ 32: [26, 1], 64: [26, 2], 128: [52, 2] } as Record<number, number[]>)[size] ?? [
    103,
    size / 128,
  ]
  return draw(drawing(n, { mac: true }), dot, size, INKS, round(n * dot, (n * dot * 185) / 824))
}

/** Whole dots off the corners: Windows and Linux show an icon as it is. */
function plate(n: number, dot = 1): Image {
  const r = n * 0.16
  const corner = round(n, r)
  return draw(drawing(n), dot, n * dot, INKS, (x, y) =>
    corner(Math.floor(x / dot), Math.floor(y / dot)) >= 0.5 ? 1 : 0,
  )
}

function template(state: State): Image {
  const rows = TEMPLATE[state].trim().split('\n')
  const d = { n: rows.length, at: () => 'k' as Ink }
  return draw(d, 2, 36, { k: '#000000' }, (x, y) => (rows[y >> 1][x >> 1] === '#' ? 1 : 0))
}

const INFO = { author: 'xcode', version: 1 }
const json = (value: unknown) => `${JSON.stringify(value, null, 2)}\n`

/** An icon for Apple's catalog: one dot is one point, so nothing is ever shrunk. */
function appIcon(platform: 'ios' | 'watchos', sizes: [points: number, scales: number[]][]) {
  const files: Record<string, File> = {}
  const images: object[] = []
  const looks = platform === 'ios' ? ['', 'dark', 'tinted'] : ['']
  const add = (points: number, scale: number, d: (night: boolean) => Drawing, dot: number) => {
    for (const look of looks) {
      const px = points * scale
      const filename = `${points}@${scale}x${look && `-${look}`}.png`
      files[filename] = draw(d(look !== ''), dot, px, look === 'tinted' ? GREYS : INKS)
      images.push({
        ...(look && { appearances: [{ appearance: 'luminosity', value: look }] }),
        filename,
        idiom: 'universal',
        platform,
        ...(scale > 1 && { scale: `${scale}x` }),
        size: `${points}x${points}`,
      })
    }
  }
  for (const [points, scales] of sizes)
    for (const scale of scales)
      add(points, scale, (night) => drawing(Math.ceil(points), { night }), scale)
  add(1024, 1, (night) => drawing(128, { night }), 8)
  return { ...files, 'Contents.json': json({ images, info: INFO }) }
}

const tokens = readFileSync(`${root}look/tokens.css`, 'utf8')
/** A colour by day and by night, from the one place that says them. */
function color(token: string): string {
  const both = tokens.match(new RegExp(`--${token}: light-dark\\((#\\w{6}), (#\\w{6})\\)`))
  if (!both) throw new Error(`no --${token} by day and night in look/tokens.css`)
  const one = (hex: string) => {
    const [red, green, blue] = rgb(hex).map((v) => `0x${v.toString(16).toUpperCase().padStart(2, '0')}`)
    return { 'color-space': 'srgb', components: { alpha: '1.000', blue, green, red } }
  }
  return json({
    colors: [
      { color: one(both[1]), idiom: 'universal' },
      {
        appearances: [{ appearance: 'luminosity', value: 'dark' }],
        color: one(both[2]),
        idiom: 'universal',
      },
    ],
    info: INFO,
  })
}

export function files(): Record<string, File> {
  const all: Record<string, File> = {}
  const put = (folder: string, some: Record<string, File>) => {
    for (const [name, file] of Object.entries(some)) all[`${folder}/${name}`] = file
  }
  const both = [2, 3]
  const phone: [number, number[]][] = [
    ...[20, 29, 38, 40, 60, 64].map((p): [number, number[]] => [p, both]),
    ...[68, 76, 83.5].map((p): [number, number[]] => [p, [2]]),
  ]
  const watch = [
    22, 24, 27.5, 29, 30, 32, 33, 40, 43.5, 44, 46, 50, 51, 54, 86, 98, 108, 117, 129,
  ].map((p): [number, number[]] => [p, [2]])
  put(`${PHONE}/AppIcon.appiconset`, appIcon('ios', phone))
  put(`${WATCH}/AppIcon.appiconset`, appIcon('watchos', watch))
  for (const catalog of [PHONE, WATCH])
    put(catalog, {
      'Contents.json': json({ info: INFO }),
      'AccentColor.colorset/Contents.json': color('ink'),
    })
  all[`${PHONE}/LaunchBackground.colorset/Contents.json`] = color('paper')

  for (const size of [16, 32, 64, 128, 256, 512, 1024]) all[`${AGENT}/mac/${size}.png`] = mac(size)
  all[`${AGENT}/icon.ico`] = [
    ...[16, 20, 24, 32, 40, 48, 64].map((n) => plate(n)),
    plate(128, 2),
  ]
  all[`${AGENT}/icon.png`] = plate(64, 2)
  for (const state of ['ok', 'warn', 'off'] as const) {
    all[`${AGENT}/tray-${state}.png`] = draw(tile(state), 2)
    all[`${AGENT}/tray-${state}-mac.png`] = template(state)
  }
  put(WEB, {
    'icon.svg': svg(drawing(16)),
    'icon-16.png': draw(drawing(16), 1),
    'icon-16-night.png': draw(drawing(16, { night: true }), 1),
    'icon-32.png': draw(drawing(32), 1),
    'icon-32-night.png': draw(drawing(32, { night: true }), 1),
    'apple-icon.png': draw(drawing(60), 3),
    'icon-192.png': draw(drawing(64), 3),
    'icon-512.png': draw(drawing(128), 4),
    'icon.png': draw(drawing(128), 4),
  })
  return all
}

const same = (a: Image, b: Image) => a.w === b.w && a.h === b.h && Buffer.from(a.px).equals(b.px)

/** What is wrong with the files as they stand. The pixels count, not the bytes: another version of
 * Node may pack them another way. */
export function wrong(): string[] {
  const all = files()
  const bad = Object.entries(all).filter(([path, want]) => {
    if (!existsSync(root + path)) return true
    const have = readFileSync(root + path)
    if (typeof want === 'string') return have.toString() !== want
    try {
      if (!Array.isArray(want)) return !same(unpng(have), want)
      const sizes = unico(have)
      return sizes.length !== want.length || sizes.some((s, i) => !same(s, want[i]))
    } catch {
      return true
    }
  })
  const extra = [PHONE, WATCH]
    .map((catalog) => `${catalog}/AppIcon.appiconset`)
    .flatMap((dir) => (existsSync(root + dir) ? readdirSync(root + dir).map((f) => `${dir}/${f}`) : []))
    .filter((path) => !(path in all))
  return [...bad.map(([path]) => path), ...extra]
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv[2] === '--check') {
    const bad = wrong()
    for (const path of bad) console.error(`not what the drawing gives: ${path}`)
    if (bad.length) process.exit(1)
  } else
    for (const [path, file] of Object.entries(files())) {
      mkdirSync(dirname(root + path), { recursive: true })
      const bytes = typeof file === 'string' ? file : Array.isArray(file) ? ico(file) : png(file)
      writeFileSync(root + path, bytes)
    }
}
