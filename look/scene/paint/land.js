import { clamp, mix, ss, h2, RNG, fbm, vn } from './light.js'
// Land, water, tree, tower, grass: painted into the same grey picture (L) and warm channel (A = accent ink) before the dither.
export const nrm = (v) => {
  const l = Math.hypot(...v)
  return v.map((a) => a / l)
}
export function Pic(w, h, L, A) {
  return { w, h, L, A, Z: new Float32Array(w * h).fill(1e9), M: new Float32Array(w * h) }
}
export const put = (P, x, y, l, z = 0, a = 0) => {
  x |= 0
  y |= 0
  if (x < 0 || y < 0 || x >= P.w || y >= P.h) return
  const i = y * P.w + x
  if (z > P.Z[i]) return
  P.Z[i] = z
  P.L[i] = l
  P.A[i] = a
  P.M[i] = z > 150 ? clamp(1 - (z - 150) / 900) : 1
}

// heightfield, column by column. ht(x,z) in metres, S sun, lit: brightness
export function terrain(
  P,
  o,
  ht,
  {
    z0 = 26,
    z1 = 1400,
    far = 0.8,
    haze = 0.0011,
    lit = 1,
    alb = 0.42,
    amb = 0.14,
    inkfar = 1.7,
    mark = null,
  },
) {
  const { F, hy, cx, H, S } = o,
    { w, h } = P
  const top = new Float32Array(w).fill(1e9)
  for (let x = 0; x < w; x++) {
    const k = (x + 0.5 - cx) / F
    let yb = h,
      pz = 0
    for (let z = z0; z < z1; z += Math.max(0.35, z * 0.006)) {
      const X = k * z,
        e = ht(X, z)
      if (e <= 0.02) continue
      const y = hy + ((H - e) * F) / z
      if (y >= yb) continue
      const d = 0.6 + z * 0.004,
        nx = (e - ht(X + d, z)) / d,
        nz = (e - ht(X, z + d)) / d,
        n = nrm([nx * 2.6, 1, nz * 2.6])
      let li = Math.max(0, n[0] * S[0] + n[1] * S[1] + n[2] * S[2])
      let sh = 1
      for (let q = 2; q < 60; q *= 1.7) {
        const g = e + ((q * S[1]) / Math.hypot(S[0], S[2])) * 1.0
        if (ht(X + S[0] * q, z + S[2] * q) > g + 0.4) {
          sh = 0.25
          break
        }
      }
      const g = 0.72 + 0.56 * fbm(X * 1.7, z * 0.5, 3, 5),
        g2 = 0.75 + 0.5 * fbm(X * 0.09, z * 0.06, 3, 9)
      const mk = mark ? mark(X, z, e) : 1
      const s = alb * (li * sh * 1.15 * lit * Math.min(1, mk) + amb) * (mk > 1 ? mk : 1) * g * g2,
        hz = 1 - Math.exp(-z * haze)
      const v = mix(s, far, hz)
      for (let yy = Math.max(0, Math.ceil(y)); yy < yb; yy++) {
        const i = yy * w + x
        P.L[i] = v * (1 + (h2(x, yy, 3) - 0.5) * 0.35 * (1 - hz))
        P.A[i] = 0
        P.Z[i] = z
        P.M[i] = clamp(1.05 - hz * inkfar)
      }
      yb = Math.max(0, Math.ceil(y))
      if (top[x] > y) top[x] = y
      if (yb <= 0) break
    }
  }
  return top
}
// far shores: thin blue lands on the horizon
export function shores(P, o, list, E = 0) {
  for (const { h: hh, v, s, f = 0.01, x0 = -1e9, x1 = 1e9 } of list)
    for (let x = 0; x < P.w; x++) {
      const e = Math.min(ss(x0, x0 + 90, x), 1 - ss(x1 - 90, x1, x))
      const y =
        hh * e * (0.35 + 0.9 * fbm((x - E) * f + s, s, 4, s)) +
        (e > 0.02 ? (h2(x - E, s) > 0.6 ? 1 : 0) : 0)
      for (let k = 0; k < y; k++) {
        const yy = o.hy - 1 - k,
          i = (yy | 0) * P.w + x
        P.L[i] = v * (1 + 0.1 * (k / y))
        P.M[i] = 0
      }
    }
}

// ombú: a short thick foot, heavy arms, a wide dome of leaf
export function ombu(
  P,
  { x, y, s = 100, seed = 7, S, lit = 1, dark = 0.1, alb = 0.52, z = 60, lean = 0 },
) {
  const r = RNG(seed),
    limbs = [],
    heads = []
  const J = [
    [0, 0, 0, 0.115],
    [0.01, 0.07, 0, 0.09],
    [0.02, 0.14, 0, 0.085],
  ]
  limbs.push(J)
  const m0 = 7
  for (let i = 0; i < m0; i++) {
    const a = (i / m0) * 6.28 + 0.4 * r(),
      R = 0.34 + 0.16 * r(),
      e = [Math.cos(a) * R + lean, 0.36 + 0.1 * r(), Math.sin(a) * R * 0.8],
      c = [Math.cos(a) * R * 0.38, 0.24 + 0.05 * r(), Math.sin(a) * R * 0.3]
    const seg = []
    for (let k = 0; k <= 8; k++) {
      const t = k / 8,
        u = 1 - t
      seg.push(
        [0, 1, 2]
          .map(
            (j) =>
              u * u * [0.02, 0.12, 0][j] + 2 * u * t * c[j] + t * t * e[j] + (r() - 0.5) * 0.012,
          )
          .concat(0.05 * (1 - t * 0.8)),
      )
    }
    limbs.push(seg)
    for (let b = 0; b < 3; b++) {
      const p = seg[4 + b],
        g = nrm([p[0] * 1.2 + (r() - 0.5) * 0.4, 0.35 + 0.3 * r(), p[2] + (r() - 0.5) * 0.5])
      const l = 0.12 + 0.1 * r()
      limbs.push(
        [0, 0.5, 1].map((t) => [
          p[0] + g[0] * l * t,
          p[1] + g[1] * l * t + 0.02 * t * t,
          p[2] + g[2] * l * t,
          0.018 * (1 - t * 0.6),
        ]),
      )
    }
  }
  for (let i = 0; i < 74; i++) {
    const a = i * 2.39996,
      q = Math.sqrt((i + 0.5) / 74),
      R = q * 0.6 * (1 + 0.12 * (r() - 0.5))
    const y = 0.36 + 0.34 * Math.sqrt(Math.max(0, 1 - q * q * 0.93)) + (r() - 0.5) * 0.05
    heads.push([Math.cos(a) * R + lean, y, Math.sin(a) * R * 0.8, 0.085 + 0.05 * r()])
  }
  for (let i = 0; i < 22; i++) {
    const a = r() * 6.28,
      R = 0.42 + 0.16 * r()
    heads.push([
      Math.cos(a) * R + lean,
      0.33 + 0.07 * r(),
      Math.sin(a) * R * 0.8,
      0.06 + 0.04 * r(),
    ])
  }
  const X = (v) => x + v[0] * s,
    Y = (v) => y - v[1] * s
  // roots
  for (let i = 0; i < 9; i++) {
    const a = (i / 9) * 6.28 + r(),
      l = 0.12 + 0.1 * r()
    limbs.push(
      [0, 0.25, 0.5, 0.75, 1].map((t) => [
        Math.cos(a) * l * t,
        0.05 * (1 - t) * (1 - t),
        Math.sin(a) * l * t,
        0.045 * (1 - t) + 0.008,
      ]),
    )
  }
  for (const seg of limbs)
    for (let i = 0; i < seg.length - 1; i++) {
      const a = seg[i],
        b = seg[i + 1],
        n = Math.ceil(Math.hypot(X(b) - X(a), Y(b) - Y(a)) * 2) + 1
      for (let k = 0; k < n; k++) {
        const t = k / n,
          q = [0, 1, 2, 3].map((j) => mix(a[j], b[j], t)),
          R = Math.max(0.55, q[3] * s)
        for (let u = -R; u <= R; u += 0.7)
          for (let v = -R; v <= R; v += 0.7) {
            const c = u * u + v * v
            if (c > R * R) continue
            const nz = -Math.sqrt(1 - c / (R * R + 0.01)),
              N = [u / R, -v / R, nz]
            const li = Math.max(0, N[0] * S[0] + N[1] * S[1] + N[2] * S[2])
            put(
              P,
              X(q) + u,
              Y(q) + v,
              (dark + li * 0.42 * lit) * (0.75 + 0.5 * vn((X(q) + u) * 0.9, (Y(q) + v) * 0.35, 3)),
              z + q[2] * 8 + nz * q[3] * 8,
            )
          }
      }
    }
  // leaves
  let cy = 0,
    top = 0
  for (const e of heads) {
    cy += e[1] / heads.length
    top = Math.max(top, e[1])
  }
  for (const [a, b, c, rr0] of heads) {
    const rr = rr0 * 1.05,
      n = ((rr * s) ** 2 * 5) | 0
    for (let i = 0; i < n; i++) {
      const u = r() * 2 - 1,
        th = r() * 6.28,
        q = Math.sqrt(1 - u * u),
        N = [q * Math.cos(th), u * 0.72 + 0.12, q * Math.sin(th)],
        R = rr * (0.55 + 0.5 * r())
      const p = [a + N[0] * R, b + N[1] * R, c + N[2] * R]
      const G = nrm([p[0] * 0.9, (p[1] - cy) * 1.7 + 0.1, p[2] * 0.9])
      const M = nrm([N[0] + G[0] * 0.42, N[1] + G[1] * 0.42, N[2] + G[2] * 0.42])
      const lo = clamp(0.5 - N[1] * 0.9)
      const li = Math.max(0, M[0] * S[0] + M[1] * S[1] + M[2] * S[2]),
        ao = ss(cy - 0.24, top + 0.05, p[1])
      const l =
        (dark * 0.6 + (li * lit * 0.95 + 0.16) * alb * (0.25 + 0.95 * ao)) *
        (0.62 + 0.75 * r()) *
        (1 - 0.55 * lo)
      put(P, X(p), Y(p), l, z + p[2] * 8 + (1 - R / rr) * 1.2)
    }
  }
}
export function lighthouse(P, { x, y, s = 56, S, lit = 1, z = 200, white = 0.98 }) {
  const side = S[0] < 0 ? -1 : 1
  const W0 = s * 0.115,
    W1 = s * 0.075,
    yt = y - s * 0.74
  for (let yy = yt; yy <= y + 2; yy++) {
    const t = (y - yy) / (s * 0.74),
      R = mix(W0, W1, Math.pow(t, 0.8))
    for (let u = -Math.round(R); u <= Math.round(R); u++) {
      const n = u / (R + 0.5),
        nz = Math.sqrt(1 - n * n)
      let li = Math.max(0, n * S[0] - nz * S[2] * 0.6 + 0.2)
      let v = (0.2 + li * 1.05 * lit) * white
      const bd = (t > 0.36 && t < 0.52) || (t > 0.72 && t < 0.86)
      if (bd) v *= 0.42
      const wx = Math.abs(u) < 1 && [0.2, 0.6].some((q) => Math.abs(t - q) < (0.6 / s) * 1.3)
      if (wx) v = 0.05
      put(P, x + u, yy, v, z)
    }
  }
  const bar = (yy, R, v) => {
    for (let u = -R; u <= R; u++) put(P, x + u, yy, typeof v == 'function' ? v(u) : v, z - 1)
  }
  const R = Math.round(W1) + 2,
    g = Math.round(yt)
  bar(g, R, 0.08)
  for (let u = -R; u <= R; u += 2)
    put(P, x + u, g - 1, 0.1, z - 1), put(P, x + u, g - 2, 0.1, z - 1)
  bar(g - 3, R, 0.12)
  const Rl = Math.max(1, Math.round(W1 * 0.62)),
    hl = Math.round(s * 0.1)
  for (let k = 1; k <= hl; k++)
    for (let u = -Rl; u <= Rl; u++) {
      const e = Math.abs(u) == Rl || k == hl
      put(P, x + u, g - k, e ? 0.1 : 0.95, z - 2, 0)
    }
  for (let k = 0; k < Rl + 2; k++) bar(g - hl - 1 - k, Rl + 1 - k, 0.08)
  put(P, x, g - hl - Rl - 3, 0.08, z)
  put(P, x, g - hl - Rl - 4, 0.08, z)
  return { lx: x, ly: (g - hl / 2) | 0 }
}
// pampas grass and rushes: the near edge
export function blade(P, x, y, len, bend, v, z, wd = 1) {
  let a = -1.571 + bend * 0.15,
    px = x,
    py = y
  for (let i = 0; i < len; i++) {
    const t = i / len
    a += bend * 0.026 * (0.3 + t * 1.6) * (90 / Math.max(40, len))
    px += Math.cos(a)
    py += Math.sin(a)
    const W = wd * (1 - t)
    for (let k = 0; k <= W; k++) put(P, px + k, py, v * (1 + 0.5 * t) + (k ? 0 : 0.05), z)
  }
  return [px, py, a]
}
export function pampas(
  P,
  {
    x,
    y,
    s = 90,
    n = 7,
    seed = 1,
    sun = -1,
    lit = 1,
    z = 10,
    dark = 0.05,
    blades = 60,
    spread = 1,
  },
) {
  const r = RNG(seed)
  for (let i = 0; i < blades; i++) {
    const b = (r() - 0.5) * 2
    blade(
      P,
      x + (r() - 0.5) * s * 0.22,
      y,
      s * (0.35 + 0.4 * r()),
      b * 1.5 * spread,
      dark + r() * 0.16 * lit,
      z + r() * 3,
      r() > 0.7 ? 1 : 0,
    )
  }
  for (let i = 0; i < n; i++) {
    const b = (r() - 0.5) * 0.55 * spread + 0.12,
      L = s * (0.72 + 0.45 * r()),
      zz = z - 1 - r() * 2
    let [px, py, a] = blade(P, x + (r() - 0.5) * s * 0.18, y, L, b, dark + 0.08, zz, 0)
    const pl = s * (0.3 + 0.14 * r()),
      wd = pl * 0.17
    for (let k = 0; k < pl; k += 0.5) {
      const t = k / pl
      const bx = px + Math.cos(a) * k,
        by = py + Math.sin(a) * k
      a += b * 0.004 + 0.0035
      const W = wd * Math.pow(Math.sin(Math.PI * clamp(t * 0.86 + 0.1)), 0.8)
      for (let q = 0; q < 5; q++) {
        const e = r() * 2 - 1,
          len = W * (0.6 + 0.6 * r())
        const hx = bx + e * len,
          hy = by + Math.abs(e) * len * 0.75 - r()
        const side = e * sun * -1
        const v = (0.5 + 0.45 * (sun < 0 ? -e : e) + 0.12 * (r() - 0.5)) * lit + 0.1
        put(P, hx, hy, clamp(v, 0.12, 1.05), zz - 0.5 - r() * 0.4)
      }
    }
  }
}
export function rushes(
  P,
  { x0, x1, y, hmin = 12, hmax = 46, n = 160, seed = 3, z = 6, dark = 0.04, lit = 1, heads = 0.25 },
) {
  const r = RNG(seed)
  for (let i = 0; i < n; i++) {
    const x = mix(x0, x1, r()),
      l = mix(hmin, hmax, r() * fbm(x * 0.03, 1, 2, seed) * 1.6)
    const [px, py] = blade(P, x, y, l, (r() - 0.4) * 0.7, dark + r() * 0.14 * lit, z + r(), 0)
    if (r() < heads)
      for (let k = 0; k < 4 + l * 0.08; k++) {
        put(P, px, py + k, 0.1, z)
        put(P, px + 1, py + k, 0.22 * lit + 0.05, z)
      }
  }
}
export function boat(P, { x, y, s = 12, z = 100 }) {
  for (let k = 0; k < s; k++) {
    const t = k / s
    for (let u = 0; u < (1 - t) * s * 0.55; u++) put(P, x + 1 + u, y - 2 - k, 1.02, z)
    for (let u = 1; u < (1 - t) * s * 0.34; u++) put(P, x - u, y - 2 - k, 0.5, z)
  }
  for (let u = -s * 0.4; u <= s * 0.6; u++) {
    put(P, x + u, y - 1, 0.08, z)
    if (u > -s * 0.3 && u < s * 0.5) put(P, x + u, y, 0.08, z)
  }
  for (let k = 0; k < s * 1.1; k++) put(P, x, y - k, 0.1, z)
}

export function bush(P, { x, y, r = 6, z = 60, seed = 1, S, lit = 1, alb = 0.5 }) {
  const q = RNG(seed * 77 + (x | 0))
  for (let i = 0; i < r * r * 5; i++) {
    const a = q() * 6.28,
      u = q() * 2 - 1,
      c = Math.sqrt(1 - u * u),
      N = [c * Math.cos(a), u, -Math.abs(c * Math.sin(a))],
      R = r * (0.6 + 0.5 * q())
    const Y = y - r * 0.45 + -N[1] * R * 0.62
    if (Y > y + 1) continue
    const li = Math.max(0, N[0] * S[0] + N[1] * S[1] + N[2] * S[2])
    put(P, x + N[0] * R * 1.25, Y, (0.06 + li * lit * alb * 1.5) * (0.6 + 0.8 * q()), z + N[2])
  }
}
export function fence(P, o, at, pts, { lit = 1, v = 0.06 } = {}) {
  let pr = null
  for (const [X, z] of pts) {
    const px = o.cx + (X / z) * o.F,
      y = at(px, z),
      h = (1.25 * o.F) / z
    for (let k = 0; k < h; k++) put(P, px, y - k, v, z - 1)
    if (pr)
      for (const f of [0.55, 0.9]) {
        const n = (Math.abs(px - pr[0]) * 1.5) | 0
        for (let i = 0; i < n; i++) {
          const t = i / n
          put(
            P,
            mix(pr[0], px, t),
            mix(pr[1] - pr[2] * f, y - h * f, t) + Math.sin(t * 3.14) * 0.8,
            v + 0.08,
            z - 0.5,
          )
        }
      }
    pr = [px, y, h]
  }
}
// standing grass on near land: strokes, sunlit on the crests, dark in the hollows
export function sward(
  P,
  o,
  at,
  ht,
  { n = 5200, z0 = 42, z1 = 330, seed = 2, lit = 1, x0 = 0.5, x1 = 1.02, shade } = {},
) {
  const r = RNG(seed),
    S = o.S,
    A = []
  for (let i = 0; i < n; i++) {
    const z = mix(z0, z1, r() ** 2.6),
      X = ((mix(x0, x1, r()) * P.w - o.cx) / o.F) * z
    A.push([z, X, r(), r()])
  }
  A.sort((a, b) => b[0] - a[0])
  for (const [z, X, a, b] of A) {
    const e = ht(X, z)
    if (e < 0.5) continue
    const px = o.cx + (X / z) * o.F
    if (px < -4 || px > P.w + 4) continue
    const c = fbm(X * 0.12, z * 0.1, 3, 12)
    if (c < 0.3) continue
    const y = hyy(o, e, z),
      l = (Math.min(1.5, 0.25 + 1.5 * a * c * c * 2.2) * o.F) / z
    const f = ss(0.42, 0.75, c),
      dk = shade ? shade(X, z) : 1
    const v = (b > 0.62 ? 0.7 * lit * dk : 0.04) + 0.1 * a
    let q = px
    for (let k = 0; k < l; k++) {
      q += 0.28 * (k / l) * (a > 0.3 ? 1 : -1)
      put(P, q, y - k, v * (0.7 + (0.5 * k) / l), z - 0.2)
    }
  }
}
const hyy = (o, e, z) => o.hy + ((o.H - e) * o.F) / z
