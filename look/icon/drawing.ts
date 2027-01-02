// The app icon: the lighthouse, the sun and the water, drawn again for each size on its own grid of
// dots and never shrunk. `drawing(48)` is the icon 48 dots wide; `make.ts` turns it into every file.

/** Night, and the horizon and lamp of the Mac's own shape, which has a clear edge around it. */
export type Kind = { night?: boolean; mac?: boolean }
export type Ink = keyof typeof INKS
export type Drawing = { n: number; at: (x: number, y: number) => Ink }

export const INKS = {
  g: '#f7a900', // gold
  p: '#ffe0a0', // gold, pale
  w: '#fbfaf6', // paper
  k: '#1b1916', // ink
  r: '#f04a1c', // the sun
  n: '#191a1f', // night
  s: '#8d877b', // stone at night
  c: '#b9b4a8', // a grey sky, and the light on its water
  d: '#d8d4ca',
}

// At 16 dots every dot counts: by hand.
const DAY16 = `
gggggggggggggggg
ggggggggggkggggg
gggggggggkkkgggg
gggggggggkwkgggg
ggggggggkkkkkggg
gggggggggwwkgggg
gggrrrgggwwkgggg
ggrrrrrggkkkgggg
grrrrrrrgwwkgggg
grrrrrrrgwwkgggg
grrrrrrrwwwkkggg
kkkkkkkkkkkkkkkk
pprrrrrppwwkpppp
gggggggggggggggg
pprrrpppppkkpppp
gggggggggggggggg`
const NIGHT16 = `
nnnnnnnnnnnnnnnn
nnnnnnnnnnnnnnnn
nnnnnnnnnnnnnnnn
nngggggggngngggg
nnnnnnnnsssssnnn
nnnnnnnnnwwnnnnn
nnnnnnnnnwwnnnnn
nnnnnnnnnsssnnnn
nnnnnnnnnwwnnnnn
nnnnnnnnnwwnnnnn
nnnnnnnnwwwnnnnn
ssssssssssssssss
nngggnnnnwwnnnnn
nnnnnnnnnnnnnnnn
nggggggnnngnnnnn
nnnnnnnnnnnnnnnn`

const R = Math.round
const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)))
  return t * t * (3 - 2 * t)
}
/** Where a dot stands in the order in which a shade fills up (Bayer, 8 x 8). */
const order = (x: number, y: number) => {
  let v = 0
  for (let i = 0; i < 3; i++) v |= (((x ^ y) >> i) & 1) << (5 - 2 * i) | ((y >> i) & 1) << (4 - 2 * i)
  return (v + 0.5) / 64
}
/** Chance that is the same each time. */
const chance = (x: number, y: number) => {
  let v = (Math.imul(x, 374761393) + Math.imul(y, 668265263)) | 0
  v = Math.imul(v ^ (v >>> 15), 0x2c1b3c6d)
  return ((v ^ (v >>> 13)) >>> 0) / 4294967296
}
// Middle and radius of each ball the cloud is made of, on 128 dots.
const CLOUD = [
  [96, 60, 22], [78, 68, 15], [112, 76, 18], [62, 78, 10],
  [118, 58, 15], [96, 38, 15], [108, 46, 13], [126, 80, 14],
]

export function drawing(n: number, { night = false, mac = false }: Kind = {}): Drawing {
  if (n === 16) {
    const rows = (night ? NIGHT16 : DAY16).trim().split('\n')
    return { n, at: (x, y) => rows[y][x] as Ink }
  }
  const u = n / 128
  const big = n > 40 // there is room for shades, a cloud and the lamp room
  const grid: Ink[][] = Array.from({ length: n }, () => Array(n).fill('g'))
  const put = (x: number, y: number, c: Ink) => {
    if (x >= 0 && y >= 0 && x < n && y < n) grid[y][x] = c
  }
  const sea = R((mac ? 0.665 : 0.705) * n) // the horizon

  // Sky
  for (let y = 0; y < n; y++)
    for (let x = 0; x < n; x++) {
      const t = y / n
      if (night) put(x, y, big && y < sea && order(x, y) < smooth(0.3, 0.72, t) * 0.42 ? 'g' : 'n')
      else put(x, y, big && order(x, y) < smooth(0.12, 0.7, t) * 0.85 ? 'p' : 'g')
    }
  if (night && big)
    for (let k = 0; k < 26; k++)
      put(R(chance(k, 3) * n), R(chance(k, 9) * n * 0.45), k % 3 ? 'w' : 'g')
  if (big)
    for (let y = 0; y < sea; y++)
      for (let x = 0; x < n; x++) {
        let lit = Number.NaN
        let near = -1
        for (const [cx, cy, r] of CLOUD) {
          const dx = x / u - cx
          const dy = y / u - cy
          const h = r * r - dx * dx - dy * dy
          if (h > 0 && Math.sqrt(h) + r * 0.4 > near) {
            near = Math.sqrt(h) + r * 0.4
            lit = 0.5 - ((dx / r) * 0.55 + (dy / r) * 0.6) * 0.75
          }
        }
        if (near < 0) continue
        const o = order(x, y)
        if (night) put(x, y, lit * 0.85 > o ? 'g' : 'n')
        else if (lit > 0.55) put(x, y, (lit - 0.55) / 0.35 > o ? 'w' : 'p')
        else put(x, y, lit / 0.5 > o ? 'p' : 'g')
      }

  // Sun, and the water with its light on it: flat strokes, longer near you
  const sunX = R(36 * u)
  const sunY = sea - R((big ? 9 : 7) * u)
  const sunR = (big ? 17.5 : 25) * u
  if (!night)
    for (let y = 0; y < sea; y++)
      for (let x = 0; x < n; x++)
        if ((x - sunX) ** 2 + (y - sunY) ** 2 <= sunR * sunR + 0.5) put(x, y, 'r')
  for (let y = sea; y < n; y++) {
    const d = (y - sea) / (n - sea)
    const long = 2 + d * 12 * u + 2
    for (let x = 0; x < n; x++) {
      const h = chance(((x + y * 5) / long) | 0, y)
      if (night) {
        put(x, y, h < 0.22 + 0.1 * (1 - d) ? 'g' : 'n')
        continue
      }
      put(x, y, h < 0.42 * (1 - d) + 0.12 ? 'p' : h > 0.93 && big && d > 0.25 ? 'k' : 'g')
      const e = Math.abs(x - sunX) / (sunR * (0.62 + d * 0.35))
      if (e < 1 && chance((x / (2 + d * 5 * u)) | 0, y * 3) > e * 0.75 + 0.12) put(x, y, 'r')
    }
  }

  // Land
  const shore = R(52 * u)
  for (let x = shore; x < n; x++) {
    const t = (x - shore) / (n - shore)
    for (let y = sea - R(smooth(0, 0.5, t) * 5 * u); y <= sea + R(smooth(0, 0.6, t) * 9 * u); y++) {
      if (night) put(x, y, big && order(x, y) < 0.5 ? 's' : 'n')
      else put(x, y, big && order(x, y) >= 0.72 ? 'g' : 'k')
    }
  }
  if (night) for (let x = 0; x < shore; x++) put(x, sea, big && x % 2 ? 'n' : 's')
  else if (!big) for (let x = 0; x < n; x++) put(x, sea, 'k')

  // Tower, in five bands, and what the water gives back of it
  const cx = R(80 * u)
  const top = Math.max(R((mac ? 30 : 33) * u), big ? 0 : 8) // the roof never leaves a small icon
  const base = sea - (big ? R(2 * u) : 1)
  const wide = big ? [8 * u, 12.5 * u] : [2.6, 3.6]
  const band = Math.max(R((base - top) / 5), big ? 1 : 2)
  for (let y = top; y <= base; y++) {
    const w = R(wide[0] + ((wide[1] - wide[0]) * (y - top)) / (base - top))
    const dark = (((y - top) / band) | 0) % 2 === 1
    for (let x = -w; x <= w; x++) {
      const s = (x + w) / (2 * w)
      const o = order(cx + x, y)
      let c: Ink
      if (night) c = dark ? (s < 0.45 ? 's' : 'n') : s < 0.35 || (s < 0.7 && o < 0.5) ? 'w' : 's'
      else if (!big) c = Math.abs(x) === w || dark || x === w - 1 ? 'k' : 'w'
      else if (x === w || (x === -w && !dark)) c = 'k'
      else if (dark) c = s < 0.3 && o < 0.35 ? 'w' : 'k'
      else c = s > 0.5 && o < (s - 0.5) * 1.7 ? 'k' : 'w'
      put(cx + x, y, c)
    }
  }
  if (big)
    for (let y = top + 1; y <= base + R(16 * u); y++) {
      const down = (sea + R(9 * u) + (y - top) * 0.42) | 0
      if (down >= n || chance(down, 5) < 0.25) continue
      const w = R(wide[1] * (0.95 - ((y - top) / (base - top)) * 0.3))
      const off = R((chance(down, 8) - 0.5) * 4 * u)
      for (let x = -w; x <= w; x++)
        put(cx + x + off, down, night ? (x < 0 ? 's' : 'n') : x < -w * 0.1 ? 'w' : 'k')
    }

  // Gallery, lamp room and roof
  const edge: Ink = night ? 's' : 'k'
  const lampW = R(big ? 6 * u : 1.6)
  const lampH = R(big ? 11 * u : 3)
  const rail = R(wide[0] + (big ? 4.5 * u : 1.4))
  for (let x = -rail; x <= rail; x++) {
    put(cx + x, top - 1, edge)
    if (!big) continue
    put(cx + x, top, edge)
    if (Math.abs(x) % R(3 * u + 0.4) === 0 || Math.abs(x) === rail)
      for (let k = 2; k < R(5 * u); k++) put(cx + x, top - k, edge)
    put(cx + x, top - R(5 * u), edge)
  }
  for (let y = top - 1 - lampH; y < top - 1; y++)
    for (let x = -lampW; x <= lampW; x++)
      put(cx + x, y, Math.abs(x) === lampW ? edge : night ? 'g' : 'w')
  if (big && !night)
    for (let y = top - lampH + R(1.5 * u); y < top - 1 - R(u); y++)
      for (let x = -R(3 * u); x <= R(3 * u); x++) put(cx + x, y, 'g')
  const roof = R(big ? 8 * u : 2)
  for (let k = 0; k <= roof; k++) {
    const w = R((lampW + (big ? 1.5 * u : 1)) * Math.sqrt(1 - (k / roof) ** 2))
    for (let x = -w; x <= w; x++) put(cx + x, top - 1 - lampH - k, edge)
  }
  for (let k = 0; k < R(big ? 5 * u : 1); k++) put(cx, top - 1 - lampH - roof - k, edge)

  // At night the light goes out over the water
  if (night) {
    const ly = top - 1 - (lampH >> 1)
    for (let x = 0; x < n; x++) {
      const d = Math.abs(x - cx)
      if (d <= lampW + 1) continue
      const w = (big ? 2 * u : 0) + d * 0.11
      for (let y = R(ly - w); y <= ly + w; y++) {
        const off = Math.abs(y - ly)
        if (order(x, y) < 0.95 - (d / n) * 0.9 - (off / (w + 1)) * 0.4)
          put(x, y, big && off < w * 0.35 ? 'p' : 'g')
      }
    }
  }
  return { n, at: (x, y) => grid[y][x] }
}
