// Puts one place together: sky, land, tree, tower, grass. Everything that costs time is done here,
// once, and kept as two small pictures: how bright each dot is, and what it is. The page adds what
// is true now (scene.ts).
import { clamp, fbm, flats, mix, RNG, Sky, ss, tower, vn } from './light.js'
import {
  boat,
  bush,
  fence,
  lighthouse,
  nrm,
  ombu,
  pampas,
  Pic,
  put,
  rushes,
  shores,
  sward,
  terrain,
} from './land.js'
// How far a painted dot is, in the few steps that matter: the distances (in metres) at which the page puts
// something of its own. The painting keeps how many of these a dot is behind.
import NEARER from '../nearer.json' with { type: 'json' }

const LANDH = (x, z) => {
  const cape = ss(
    0,
    1,
    (x -
      (40 -
        112 * Math.exp(-Math.pow((z - 345) / 85, 2)) +
        14 * Math.sin(z * 0.021) +
        Math.max(0, z - 430) * 0.05)) /
      52,
  )
  const near =
    ss(0, 1, (x - (9 + 0.21 * z) + 5 * Math.sin(z * 0.09)) / 16) *
    Math.exp(-Math.pow((z - 92) / 58, 2))
  return (
    cape *
      (3.5 +
        9 * fbm(x * 0.011, z * 0.007, 3, 2) * ss(110, 250, z) +
        34 * ss(420, 1000, z) * ss(40, 330, x) * fbm(x * 0.004, z * 0.003, 2, 8)) +
    near * (3.6 + 4.6 * fbm(x * 0.055, z * 0.05, 2, 4) + 1 * vn(x * 0.2, z * 0.17, 6)) -
    0.6
  )
}
let sky
// `q` is what places.js says of the place. `q.more` dots are added at the left of the drawing for
// wide windows; every x in `q` counts from the drawing's own left edge.
export function build(q) {
  const E = q.more || 0,
    W0 = q.w,
    w = q.w + E,
    h = q.h,
    k = q.k || 1,
    hy = q.hy,
    night = !!q.night,
    F = q.F || W0 * 0.9,
    cx = (q.cx ?? W0 / 2) + E,
    TZ = 95,
    HT = q.ht || LANDH
  const o = { w, h, F, hy, cx, H: 9 },
    r = RNG(q.seed || 3),
    B = []
  for (const t of q.towers) tower(B, r, ...t)
  flats(B, r, q.flats ?? 20, 18, 72)
  if (q.lid)
    for (let i = 0; i < q.lid; i++) {
      const z = 14 + Math.pow(r(), 0.8) * 58,
        x = (r() - 0.38) * z * 1.9
      const n = (3 + r() * 4) | 0,
        W = 2.2 + r() * 3
      for (let j = 0; j < n; j++) {
        const u = (j / (n - 1) - 0.5) * 2
        B.push([
          x + u * W * 1.6,
          q.base + 0.5 + (1 - u * u) * 1.5 * r(),
          z + (r() - 0.5) * W * 2,
          W * (0.42 + 0.3 * (1 - u * u)),
          0.62,
        ])
      }
    }
  for (const t of q.moreTowers || []) tower(B, r, ...t)
  o.balls = B
  o.base = q.base
  const S = (o.S = nrm(q.S))
  o.sky = {
    skyTop: 0.86,
    skyLow: 0.47,
    glow: 0.3,
    amb: 0.3,
    sunI: 1.08,
    hazeL: 0.6,
    hazeK: 0.009,
    disp: 1.25,
    cirrus: 0.8,
    ...q.sky,
  }
  sky ??= new Sky()
  const R = sky.render(o),
    P = Pic(w, h, R.L, new Float32Array(w * h))
  P.G = new Float32Array(w * h).fill(1)
  for (let i = 0; i < w * hy; i++) {
    const c = 1 - R.K[i]
    if (c > 0.02) {
      const l = R.L[i]
      P.L[i] = mix(l, clamp((l - 0.5) * 1.5 + 0.52), c * (q.cc ?? 1))
    }
  }
  if (q.haze)
    for (let y = 0; y < hy; y++)
      for (let x = 0; x < w; x++) {
        const i = y * w + x
        P.L[i] = mix(
          P.L[i],
          q.hazeTo ?? 1.05,
          clamp(q.haze((x - E) / W0, y / hy)) * (R.K[i] * 0.95 + 0.05),
        )
      }
  if (q.post) q.post(P, o, E)
  if (q.stars) {
    const star = (r, x0, x1, n) => {
      for (let i = 0; i < n; i++) {
        const x = (x0 + r() * (x1 - x0)) | 0,
          y = (r() ** 1.3 * hy * 0.86) | 0,
          j = y * w + x
        if (R.K[j] < 0.97 || q.quiet?.(x - E, y)) continue
        const b = r()
        P.L[j] = 1.2
        P.M[j] = b > 0.6 ? 1 : 0
        if (b > 0.965)
          for (const [a, c] of [
            [1, 0],
            [-1, 0],
            [0, 1],
            [0, -1],
          ]) {
            const i = (y + c) * w + x + a
            if (i > 0) P.L[i] = 0.6
          }
      }
    }
    star(RNG(77), E, w, q.stars)
    if (E) star(RNG(78), 0, E, ((q.stars * E) / W0) | 0)
  }
  if (q.sun) {
    const [sx, sy, sr] = q.sun
    for (let y = -sr; y <= sr; y++)
      for (let x = -sr; x <= sr; x++) {
        if (Math.hypot(x + 0.5, y + 0.5) > sr) continue
        const X = (E + sx + x) | 0,
          Y = (sy + y) | 0
        if (X < 0 || Y < 0 || X >= w || Y >= hy) continue
        const i = Y * w + X
        if (q.moon) {
          P.L[i] = 1.1
          P.M[i] = 0
        } else P.A[i] = 1
      }
  }
  shores(
    P,
    o,
    [
      { h: 10 * k, v: night ? 0.16 : 0.42, s: 2, f: 0.012 },
      { h: 6 * k, v: night ? 0.12 : 0.3, s: 5, f: 0.02, x0: E + W0 * 0.36 },
    ],
    E,
  )
  const tx = q.tree == null ? null : q.tree + E,
    X0 = (((tx ?? w) - cx) / F) * TZ,
    lit = night ? 0.75 : 1
  terrain(P, o, HT, {
    lit,
    far: q.far ?? (night ? 0.2 : 0.5),
    alb: q.alb ?? (night ? 0.34 : 0.5),
    amb: q.amb ?? (night ? 0 : 0.1),
    mark: (X, z) => {
      if (tx == null) return 1
      const dx = (X - X0 - 7) / 12,
        dz = (z - TZ - 1) / 3.6,
        d = dx * dx + dz * dz
      return d < 1.3 ? 0.12 + 0.6 * ss(0.6, 1.3, d) : 1
    },
  })
  const at = (px, z) => hy + ((o.H - Math.max(0, HT(((px - cx) / F) * z, z))) * F) / z,
    l2 = q.tl ?? (night ? 0.62 : 1)
  const ground = []
  for (let x = 0; x < w; x++) ground.push(Math.round(at(x, 300)))
  const lx = q.light + E,
    li = lighthouse(P, { x: lx, y: ground[lx], s: q.ls, S, z: 150, lit: l2 })
  for (const [x, s, b, sd] of q.palms || [])
    palm(P, {
      x: x + E,
      y: ground[x + E] + 1,
      s,
      bend: b,
      seed: sd,
      lit: l2,
      z: 152,
      sun: Math.sign(S[0]),
    })
  for (const [x, b] of q.bushes || [])
    bush(P, { x: x + E, y: ground[x + E] + 2, r: b, z: 153, seed: b, S, lit: l2 })
  boat(P, { x: q.boat + E, y: hy + 5, s: q.bs || 11 * k, z: 149 })
  // what the river mirrors: the far things, without the near bank and the tree
  const far = { L: P.L.slice(0, w * hy), M: P.M.slice(0, w * hy) }
  const wz = new Float32Array(w * h)
  for (let y = hy; y < h; y++) {
    const zz = (o.H * F) / (y - hy + 0.55)
    for (let x = 0; x < w; x++) {
      const i = y * w + x
      if (P.Z[i] >= zz) {
        P.Z[i] = zz
        wz[i] = zz
      }
    }
  }
  if (q.nearLand !== 0) {
    sward(P, o, at, HT, {
      lit: l2,
      x0: (E + W0 * 0.5) / w,
      x1: (E + W0 * 1.02) / w,
      shade: (X, z) => {
        const a = (X - X0 - 7) / 12,
          b = (z - TZ - 1) / 3.6
        return a * a + b * b < 1 ? 0.25 : 1
      },
    })
    if (tx != null) {
      fence(
        P,
        o,
        at,
        [...Array(9)].map((_, i) => [X0 + 9 + i * 4.2, TZ + 18 - i * 2.2]),
      )
      for (const [bx, bz, rr, s] of [
        [-70, 140, 5, 1],
        [-52, 150, 4, 2],
        [40, 125, 7, 3],
        [88, 130, 9, 4],
        [-20, 160, 4, 5],
        [64, 88, 6, 6],
      ])
        if (tx + bx < w)
          bush(P, { x: tx + bx, y: at(tx + bx, bz) + 1, r: rr * k, z: bz, seed: s, S, lit: l2 })
    }
  }
  if (tx != null)
    ombu(P, {
      x: tx,
      y: at(tx, TZ) + 3,
      s: q.ts,
      S,
      z: TZ,
      seed: 5,
      alb: q.treealb ?? (night ? 0.42 : 0.74),
      dark: night ? 0 : 0.05,
      lit: l2,
    })
  const b = h + 3
  for (const [x, s, n, sd, yy, sp] of q.plumes || [])
    pampas(P, {
      x: x + E,
      y: yy ?? b + 2,
      s,
      n,
      seed: sd,
      lit: l2,
      spread: sp ?? 1,
      sun: Math.sign(S[0]),
    })
  for (const e of q.rush || []) rushes(P, { y: b, lit: l2, ...e, x0: e.x0 + E, x1: e.x1 + E })
  const water = new Uint8Array(w * h)
  for (let i = 0; i < w * h; i++) water[i] = wz[i] && P.Z[i] === wz[i] ? 1 : 0
  const hx = q.house + E,
    round = (v) => Math.round(v * 1000) / 1000
  return {
    P,
    far,
    water,
    li,
    ls: q.ls,
    meta: {
      w,
      h,
      horizon: hy,
      F: round(F),
      cx,
      H: o.H,
      night,
      light: [li.lx, li.ly],
      house: hx,
      ground: ground.slice(hx, hx + 44),
      shore: [q.shore[0] + E, q.shore[1] + E],
      sun: q.sun && !q.moon ? q.sun[0] + E : q.moon && q.sun ? q.sun[0] + E : -1,
      sunSide: Math.sign(S[0]),
      beam: !!q.beam || night,
      reach: q.w * 0.1,
      glint: q.water.glint ?? 1.05,
      near: q.water.near ?? 0.55,
      glintInk: q.water.gink ?? 1,
    },
  }
}
// butiá palm: trunk, then fronds that arch out and hang. Each frond is a line with leaflets under it, and air between the fronds.
function palm(P, { x, y, s = 26, bend = 0, z = 152, lit = 1, seed = 1, sun = -1 }) {
  const r = RNG(seed),
    H = (s * 0.7) | 0
  let px = x
  for (let k = 0; k < H; k++) {
    px = x + bend * Math.pow(k / H, 2) * s * 0.12
    put(P, px, y - k, (sun < 0 ? 0.62 : 0.08) * lit, z)
    put(P, px + 1, y - k, (sun < 0 ? 0.05 : 0.6) * lit, z)
  }
  const cx = px + 0.5,
    cy = y - H,
    L = s * 0.42
  for (const [a0, l, v] of [
    [-2.75, 1, 0.1],
    [-0.4, 1, 0.1],
    [-2.35, 1.05, 0.5],
    [-0.8, 1.05, 0.12],
    [-1.95, 0.95, 0.7],
    [-1.2, 0.95, 0.3],
    [-3.3, 0.8, 0.04],
    [0.15, 0.8, 0.04],
  ]) {
    let a = a0 + (r() - 0.5) * 0.16,
      X = cx,
      Y = cy
    const d = Math.cos(a) > 0 ? 1 : -1,
      n = L * l
    for (let k = 0; k < n; k++) {
      const t = k / n
      a += d * (0.05 + 0.12 * t) * (24 / s)
      X += Math.cos(a)
      Y += Math.sin(a)
      put(P, X, Y, v * lit, z - 1)
      if (t > 0.25 && k % 2 === 0)
        for (let j = 1; j <= 1 + (t > 0.45 ? 1 : 0); j++)
          put(P, X - d * 0.3 * j, Y + j, 0.05, z - 1)
    }
  }
  put(P, cx, cy + 1, 0.05, z - 2)
  put(P, cx - 1, cy + 1, 0.05, z - 2)
}

// light: the brightness, then under it what the river mirrors. marks: what each dot is (../marks.js).
export function pack({ P, far, water, li, ls, meta }) {
  const { w, h } = P,
    hy = meta.horizon,
    n = w * h,
    picture = (H, fn) => {
      const c = document.createElement('canvas')
      c.width = w
      c.height = H
      const g = c.getContext('2d'),
        im = g.createImageData(w, H)
      for (let i = 0; i < w * H; i++) {
        const v = fn(i)
        for (let j = 0; j < 3; j++) im.data[i * 4 + j] = v[j]
        im.data[i * 4 + 3] = 255
      }
      g.putImageData(im, 0, 0)
      return c.toDataURL('image/png').split(',')[1]
    }
  const byte = (v) => Math.round(clamp(v / 1.3) * 255),
    hidden = (i) => i < w * hy && (Math.abs(P.L[i] - far.L[i]) > 0.004 || P.M[i] !== far.M[i])
  const lamp = new Uint8Array(n),
    [lx, ly] = meta.light,
    Rl = Math.max(1, Math.round(ls * 0.075 * 0.62)),
    hl = Math.round(ls * 0.1)
  for (let y = ly - hl; y <= ly + hl; y++)
    for (let x = lx - Rl; x <= lx + Rl; x++) {
      const i = y * w + x
      if (Math.abs(P.Z[i] - 148) < 0.01 && P.L[i] > 0.8) lamp[i] = 1
    }
  // the river is computed, so its own dots are never read: they take the last colour above them, which costs nothing to keep
  const L = new Uint8Array(n)
  for (let i = 0; i < n; i++) L[i] = water[i] && i >= w ? L[i - w] : byte(P.L[i])
  let last = 0
  const light = picture(h + hy, (i) => {
    if (i < n) return [L[i], L[i], L[i]]
    const j = i - n
    last = hidden(j) ? byte(far.L[j]) : L[j]
    return [last, last, last]
  })
  const eighths = (v) => Math.round(clamp(v) * 7)
  const marks = picture(h, (i) => {
    const d = NEARER.filter((z) => P.Z[i] >= z).length
    return [
      (d << 4) | (water[i] << 3) | (lamp[i] << 2) | (P.A[i] > 0 ? 2 : 0) | (hidden(i) ? 1 : 0),
      water[i] ? 0 : (eighths(P.M[i]) << 5) | (hidden(i) ? eighths(far.M[i]) << 2 : 0),
      water[i] ? 0 : eighths(P.G[i]) << 5,
    ]
  })
  return { light, marks }
}
