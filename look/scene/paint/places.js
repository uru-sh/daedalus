// Every picture that is kept: the place, the hour, the weather. `node`-free: read by paint.html.
import { clamp, fbm, mix, RNG, ss } from './light.js'

const LOW = [-0.82, 0.3, -0.1]
const HOURS = {
  dawn: {
    S: [0.8, 0.2, 0.12],
    sky: {
      skyTop: 1.02,
      skyLow: 0.74,
      glow: 0.25,
      amb: 0.5,
      sunI: 0.95,
      cirrus: 0.5,
      hazeL: 0.86,
      hazeK: 0.02,
    },
    water: { glint: 0.95, near: 0.8 },
    far: 0.74,
    alb: 0.52,
    amb: 0.16,
    mist: 1,
  },
  day: { S: LOW, sky: {}, water: { glint: 1.05 } },
  dusk: {
    S: [-0.86, 0.12, 0.1],
    sky: { skyTop: 0.62, skyLow: 0.36, glow: 0.55, amb: 0.14, sunI: 0.95, cirrus: 1, hazeL: 0.44 },
    water: { glint: 1.2, near: 0.45 },
    far: 0.3,
    alb: 0.3,
    amb: 0.05,
    tl: 0.55,
    treealb: 0.4,
    cc: 0.9,
    beam: 1,
  },
  night: {
    night: 1,
    S: [-0.62, 0.62, -0.1],
    moon: 1,
    stars: 520,
    sky: {
      skyTop: -0.22,
      skyLow: 0.2,
      glow: 0.05,
      amb: 0,
      sunI: 1.35,
      hazeL: 0.12,
      hazeK: 0.012,
      cirrus: 0.05,
      dens: 4,
    },
    cc: 0.55,
    water: { glint: 0.9, gink: 0, near: 0.35 },
    hazeTo: 0,
  },
}
// Weather for "something is wrong": the light goes out of the picture. Gold leaves the sky, one strip is left at the horizon.
const grey = (P, { w, hy }, x0, x1, y0) => {
  for (let y = 0; y < hy; y++)
    for (let x = 0; x < w; x++)
      P.G[y * w + x] = ss(y0, hy - 1, y) * 0.9 * ss(x0, x0 + 60, x) * (1 - ss(x1 - 120, x1, x))
}
const rain = (P, o, { x0, x1, y0, v = 0.16, n = 700, to = 0 }) => {
  const r = RNG(5)
  for (let k = 0; k < n; k++) {
    const x = mix(x0, x1, r()),
      e = Math.sin(Math.PI * clamp((x - x0) / (x1 - x0))),
      y = mix(y0, o.hy - 6, r()),
      l = 5 + r() * 16
    if (r() > e * 1.2) continue
    for (let j = 0; j < l; j++) {
      const X = (x - j * 0.32) | 0,
        Y = (y + j) | 0
      if (Y >= o.hy - 1 || X < 0 || X >= o.w) break
      const i = Y * o.w + X
      P.L[i] = mix(P.L[i], to, v)
    }
  }
}
const mist = (P, { w, hy }) => {
  for (let y = hy - 26; y < hy; y++)
    for (let x = 0; x < w; x++) {
      const i = y * w + x
      P.L[i] = mix(
        P.L[i],
        1.02,
        0.62 * ss(hy - 26, hy - 6, y) * (0.4 + 0.8 * fbm(x * 0.012, y * 0.16, 3, 7)),
      )
    }
}
const STORM = {
  S: [-0.3, 0.75, -0.3],
  sky: {
    skyTop: 0.7,
    skyLow: 1,
    glow: 0,
    amb: 0.3,
    sunI: 0.8,
    hazeL: 0.92,
    hazeK: 0.012,
    cirrus: 0.3,
    dens: 4,
    disp: 1.7,
  },
  lid: 34,
  base: 4.4,
  water: { glint: 0, near: 0.72 },
  far: 0.62,
  alb: 0.4,
  amb: 0.16,
  tl: 0.8,
  cc: 1.1,
}
const STORMNIGHT = {
  ...HOURS.night,
  S: [-0.3, 0.75, -0.3],
  moon: 0,
  stars: 60,
  sky: {
    skyTop: -0.1,
    skyLow: 0.16,
    glow: 0,
    amb: 0.1,
    sunI: 1.5,
    hazeL: 0.2,
    hazeK: 0.01,
    cirrus: 0,
    dens: 4,
    disp: 1.7,
  },
  lid: 34,
  base: 4.4,
  water: { glint: 0, near: 0.4 },
  cc: 0.6,
}

/** What place.js needs to build one of them: `home-day`, `phone-storm`, `wide-night`. */
export function place(name) {
  const [where, hour] = name.split('-'),
    wrong = hour.startsWith('storm'),
    q = { ...{ storm: STORM, stormnight: STORMNIGHT, ...HOURS }[hour] },
    n = !!q.night,
    dark = hour === 'stormnight'
  const sun = (day, dawn, dusk, moon, r) =>
    wrong ? null : hour === 'night' ? [...moon, r - 1] : [...{ day, dawn, dusk }[hour], r]
  const weather = (g, r) => (P, o, E) => {
    if (wrong) {
      grey(P, o, ...g(E))
      rain(P, o, { ...r(E), v: dark ? 0.5 : 0.2, to: dark ? 0 : 0.1 })
    }
    if (q.mist) mist(P, o)
  }
  const small = where === 'homes'
  if (where === 'home' || small) {
    const w = 606,
      h = 216,
      hy = 150
    Object.assign(q, {
      w,
      h,
      hy,
      F: 350,
      cx: 352,
      k: 0.8,
      tree: 524,
      ts: 88,
      light: 398,
      ls: 58,
      flats: 14,
      towers: [
        [9.5, 33, 6, 9.6, 1, 40],
        [2.5, 36, 4.2, 5.4, 0.4, 20],
        [17.5, 40, 4.4, 5.8, 1, 18],
        [-17, 56, 3, 2.6, 0.4, 14],
      ],
      boat: small ? 338 : 286,
      house: 409,
      shore: [120, 372],
      palms: [
        [380, 30, -1, 2],
        [462, 26, 1, 1],
      ],
      bushes: [
        [372, 4],
        [389, 3],
        [456, 5],
      ],
      plumes: [
        [596, 62, 6, 12],
        [572, 42, 4, 15],
      ],
      rush: [{ x0: 500, x1: 606, seed: 6 }],
      sun: sun(
        [small ? 284 : 214, hy - 22],
        [small ? 340 : 330, hy - 11],
        [small ? 284 : 214, hy - 4],
        [300, 44],
        11,
      ),
      quiet: (x, y) => x < 134 && y < 112,
      haze: n
        ? (x, y) => 1 - ss(0.24, 0.6, x + y * 0.2)
        : hour === 'dusk'
          ? (x, y) => 1 - ss(0.26, 0.86, x + y * 0.45)
          : (x, y) => 1 - ss(0.4, 1, x + y * 0.42),
      post: weather(
        () => [150, 470, dark ? hy - 16 : hy - 26],
        () => ({ x0: 200, x1: 372, y0: 66 }),
      ),
    })
  }
  // the landing page and sign-in: drawn 720 dots wide, and 600 more of open river at the left for wide windows
  if (where === 'wide') {
    const w = 720,
      h = 450,
      hy = 315,
      more = 600
    Object.assign(q, {
      w,
      h,
      hy,
      more,
      tree: 606,
      ts: 168,
      light: 430,
      ls: 80,
      boat: 343,
      flats: 20,
      towers: [
        [11, 34, 5.8, 9.2, 1, 40],
        [5, 36, 4.2, 5.4, 0.4, 20],
        [19, 40, 4, 5.4, 1, 16],
        [-22, 54, 3.2, 3.2, 0.4, 14],
        [-12, 62, 2.6, 2.2, 0, 12],
      ],
      moreTowers: [
        [-27, 33, 2.4, 1.9, 0.3, 12],
        [-25, 24, 1.5, 1.1, 0.2, 12],
        [-31, 29, 1.7, 1.5, 0.2, 12],
        [-32, 42, 2.6, 1.6, 0.3, 12],
      ],
      house: 446,
      shore: [60, 392],
      palms: [
        [404, 40, -1, 2],
        [498, 34, 1, 1],
      ],
      bushes: [
        [394, 5],
        [416, 4],
        [490, 5],
      ],
      plumes: [
        [30, 104, 8, 4],
        [88, 70, 5, 9],
        [698, 96, 7, 12],
        [650, 60, 4, 15],
        [-330, 96, 7, 21],
        [-280, 64, 4, 22],
        [-560, 84, 6, 23],
      ],
      rush: [
        { x0: 0, x1: 230, seed: 2, heads: 0 },
        { x0: 530, x1: 720, seed: 6 },
        { x0: -420, x1: -40, seed: 8, heads: 0.1, n: 200 },
        { x0: -600, x1: -430, seed: 9, heads: 0, n: 110 },
      ],
      sun: sun([257, 287], [352, hy - 17], [257, hy - 6], [330, 90], 16),
      quiet: (x, y) => x < 430 && y < 236,
      haze: n
        ? (x, y) => 1 - ss(0.3, 0.8, x + y * 0.3)
        : hour === 'dusk'
          ? (x, y) => 1 - ss(0.4, 1.0, x * 0.92 + y * 0.6)
          : (x, y) => 1 - ss(0.56, 1.12, Math.max(-0.12, x) * 0.92 + y * 0.66),
      post: weather(
        () => [],
        () => ({}),
      ),
    })
  }
  // the phone has its own place to stand: nearer to the lighthouse, the house beside it, no tree.
  // `tall` is the same place with a whole screen of sky, for words to stand on
  // (its moon is above the picture: only the light on the water is seen)
  const tall = where === 'tall'
  if (where === 'phone' || tall) {
    const w = 195,
      h = tall ? 422 : 206,
      hy = tall ? 332 : 152,
      more = 160
    Object.assign(q, {
      w,
      h,
      hy,
      more,
      F: tall ? 290 : 236,
      cx: 70,
      k: 0.7,
      light: 110,
      ls: tall ? 104 : 84,
      flats: 0,
      towers: [
        [21.5, 44, 5.2, 10.5, 0.6, 40],
        [-7, 64, 3, 2.2, 0.2, 12],
      ],
      moreTowers: [[-34, 60, 3, 2.4, 0.2, 12]],
      boat: 66,
      bs: 10,
      house: 124,
      shore: [8, 96],
      ht: (x, z) => {
        const e = ss(
          0,
          1,
          (x - (24 - 34 * Math.exp(-Math.pow((z - 310) / 70, 2)) + 8 * Math.sin(z * 0.03))) / 26,
        )
        return e * (3.8 + 6 * fbm(x * 0.014, z * 0.009, 3, 2) * ss(130, 250, z)) - 0.5
      },
      nearLand: 0,
      palms: [[92, 30, -1, 2]],
      bushes: [
        [86, 3],
        [172, 4],
      ],
      plumes: tall ? [] : [[6, 44, 4, 4, 212, 0.8]],
      rush: [
        { x0: 150, x1: 195, seed: 6, n: 30, hmax: 14 },
        { x0: 0, x1: 52, seed: 2, n: 50, hmax: 22 },
        { x0: -160, x1: -10, seed: 7, n: 90, hmax: 22 },
      ],
      sun: sun([36, hy - 24], [62, hy - 9], [36, hy - 4], [142, tall ? -20 : 44], 10),
      quiet: (x, y) => (tall ? x < 178 && y < 205 : x < 112 && y < 82),
      haze: n
        ? (x, y) => 1 - ss(0.2, 0.7, x * 0.7 + y * 0.4)
        : (x, y) => 1 - ss(0.55, 1.16, Math.max(-0.1, x) * 0.62 + y * 0.84),
      post: weather(
        (E) => [E - 60, E + 190, hy - 26],
        (E) => ({ x0: E - 10, x1: E + 86, y0: 70, n: 300 }),
      ),
    })
  }
  return q
}
