// What is true now, drawn over a painted place: the keeper's house with a window for each computer,
// the lights on the far shore, and the shine of it all on the grass.
//
// The first eight computers are windows of the house, in the order they are given: up to four on one
// floor, then a second floor. Each one after that is one light on the far shore, from the middle
// outward, and none moves when another is added.
// How far a painted dot is, in the few steps that matter: the distances (in metres) at which the page puts
// something of its own. The painting keeps how many of these a dot is behind.
import NEARER from './nearer.json' with { type: 'json' }

/** A painted place, as places.json has it. Everything is counted in dots. */
export interface Place {
  w: number
  h: number
  /** the row where the water begins */
  horizon: number
  /** the eye: its focal length, the middle of its view, its height over the water */
  F: number
  cx: number
  H: number
  night: boolean
  /** the lamp of the lighthouse */
  light: number[]
  /** the left edge of the house, and the row of the grass for each dot from there on */
  house: number
  ground: number[]
  /** where the far shore begins and ends */
  shore: number[]
  /** the column of the sun or the moon, -1 without one */
  sun: number
  sunSide: number
  /** the lamp throws a beam */
  beam: boolean
  /** and the light of it falls to a third after so many dots */
  reach: number
  glint: number
  glintInk: number
  near: number
}

/** The window of computer `i`. */
export interface Window {
  i: number
  x: number
  y: number
  w: number
  h: number
}

/** What a dot of ours is: 0 takes the ink its brightness asks for, the others are an ink. */
const TONE = 0
const GOLD = 2
const INK = 3
const LIT_EDGE = 4
const PALE_GOLD = 5

interface Building extends Window {
  on: boolean
}

export interface Drawn {
  windows: Window[]
  /** For each dot: brightness, what it is, how far it is, and if there is one. Only the box is filled. */
  dots: Uint8Array<ArrayBuffer>
}

const byte = (v: number) => Math.round(Math.min(1, Math.max(0, v / 1.3)) * 255)

export function drawHouse(place: Place, on: boolean[]): Drawn {
  const { w, h, night, horizon, house: left } = place
  const dots = new Uint8Array(w * h * 4)
  const far = new Float32Array(w * h).fill(1e9)
  const set = (x: number, y: number, tone: number, what = TONE, z = 149) => {
    x |= 0
    y |= 0
    const i = y * w + x
    if (x < 0 || y < 0 || x >= w || y >= h || z > (far[i] as number)) return
    far[i] = z
    dots.set([byte(tone), what, NEARER.indexOf(z) + 1, 255], i * 4)
  }

  const wall = night ? 0.6 : 1.02
  const shade = night ? 0.28 : 0.62
  const roof = night ? 0.2 : 0.3
  const sunLeft = place.sunSide < 0

  const inHouse = Math.min(8, on.length)
  const low = Math.min(4, inHouse)
  const upstairs = inHouse > low
  const gap = low < 2 ? 7 : 5
  const width = 3 + low * 7 + gap
  const floor = 10
  const height = floor + (upstairs ? 9 : 0)
  const base = Math.min(...place.ground.slice(0, width)) + 1
  const side = 5
  const eaves = 6

  const beforeDoor = Math.ceil(low / 2)
  const rooms: Building[] = Array.from({ length: inHouse }, (_, i) => {
    const column = i % 4
    const x = left + 3 + column * 7 + (column < beforeDoor ? 0 : gap)
    return { i, x, y: base - (i < 4 ? 5 : 14), w: 4, h: 5, on: on[i] === true }
  })
  const village = farShore(place, on)

  for (const hut of village) {
    for (let u = 0; u < hut.w; u++) {
      for (let k = 0; k < 3; k++)
        set(hut.x + u, hut.y - k, night ? 0.05 : wall, night ? INK : TONE, 600)
      set(hut.x + u, hut.y - 3, 0.05, INK, 600)
      if (u > 0 && u < hut.w - 1) set(hut.x + u, hut.y - 4, 0.05, INK, 600)
    }
    for (const light of hut.lights)
      for (let k = 0; k < 2; k++)
        set(
          light.x,
          light.y + k,
          night ? 0.4 : 0.05,
          light.on ? (night ? PALE_GOLD : GOLD) : night ? TONE : INK,
          599,
        )
  }

  // the walls: a front in the light, a side in the shade, and a line where they end
  for (let y = 0; y < height; y++) {
    for (let u = 0; u < width; u++)
      set(left + u, base - y, wall * (0.95 + ((u * 7 + y * 3) % 5 === 0 ? 0.05 : 0)))
    for (let u = 0; u < side; u++) set(left + width + u, base - y, sunLeft ? shade * 0.75 : wall)
  }
  for (let y = 0; y <= height; y++) {
    set(left - 1, base - y, 0.05, INK)
    set(left + width + side, base - y, 0.05, INK)
  }

  // the roof leans back over the side
  for (let k = 0; k <= eaves; k++) {
    const lean = Math.round(((k * side) / eaves) * 0.9)
    for (let u = -2; u <= width; u++) {
      const edge = k === 0 || k === eaves || u === -2
      set(
        left + lean + u,
        base - height - k,
        edge ? 0.05 : roof + ((u + lean) % 4 === 0 ? -0.12 : 0.22),
        edge ? INK : TONE,
        148,
      )
    }
    for (let u = 0; u <= side + 1; u++) {
      const x = left + width + 1 + u
      const under = k <= eaves * (1 - Math.abs(u - side * 0.45) / (side * 0.62)) + 0.5
      if (x <= left + width + side + 1 && under && x > left + lean + width)
        set(x, base - height - k, sunLeft ? shade * 0.6 : 0.9, TONE, 148)
    }
  }
  for (let u = 0; u <= width + side + 1; u++) set(left - 1 + u, base - height, 0.05, INK, 147.5)
  if (upstairs)
    for (let u = 0; u < width; u++) set(left + u, base - floor, u % 2 ? 0.35 : wall, TONE, 148)

  // the chimney and the door
  for (let y = 0; y < 5; y++)
    for (const c of [0, 1, 2]) {
      const edge = y === 4 || c === 0
      set(
        left + width - 4 + c,
        base - height - eaves - y + 1,
        y === 4 ? 0.05 : c === 2 ? shade : wall,
        edge ? INK : TONE,
        147,
      )
    }
  const door = left + 3 + beforeDoor * 7
  for (let y = 0; y < 8; y++)
    for (let u = -1; u < 3; u++) {
      const edge = y === 7 || u === -1 || u === 2
      set(door + u - 1, base - y, edge || (u + y) % 2 ? 0.05 : wall, edge ? INK : TONE, 147)
    }

  for (const room of rooms) {
    for (let y = -1; y <= room.h; y++)
      for (let u = -1; u <= room.w; u++) {
        const across = y < 0 || y === room.h
        const upright = u < 0 || u === room.w
        if (across && upright) continue
        const glass = room.on ? (u === 0 && y === 0 && !night ? LIT_EDGE : GOLD) : INK
        set(room.x + u, room.y + y, 0.05, across || upright ? INK : glass, 147)
      }
    if (!room.on && !night) set(room.x + room.w - 1, room.y, 0.9, LIT_EDGE, 146)
    if (!room.on && night)
      for (let u = -1; u <= room.w; u++) set(room.x + u, room.y + room.h, 0.4, TONE, 146)
    // light falls out of a lit window onto the grass
    if (room.on && night && room.y > base - floor)
      for (let k = 1; k < 6; k++)
        for (let u = -k; u < room.w + k; u++)
          if ((u + k) % 2 === 0 && (k < 3 || u % 3 === 0)) set(room.x + u, base + k, 1, GOLD, 140)
  }

  const windows = [...rooms, ...village.flatMap((hut) => hut.lights)]
  return { windows: windows.map(({ i, x, y, w, h }) => ({ i, x, y, w, h })), dots }

  function farShore({ shore }: Place, on: boolean[]) {
    const [from = 0, to = 0] = shore
    const huts: { x: number; y: number; w: number; lights: Building[] }[] = []
    let seed = 4242
    const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647
    for (let i = 8, j = 0; i < on.length; j++) {
      const lights = Math.min(on.length - i, j % 3 === 1 ? 1 : 2 + (j % 5 === 0 ? 1 : 0))
      let x = (from + to) / 2 + (j % 2 ? 1 : -1) * (Math.ceil(j / 2) * 8.6 + random() * 2.4)
      if (x < from || x > to) x = from + random() * (to - from)
      x = Math.round(x)
      const y = horizon - 1 - (j % 3 === 2 ? 5 : 1)
      huts.push({
        x,
        y,
        w: 2 + lights * 2,
        lights: Array.from({ length: lights }, (_, c) => ({
          i: i + c,
          x: x + 1 + c * 2,
          y: y - 1,
          w: 1,
          h: 2,
          on: on[i + c] === true,
        })),
      })
      i += lights
    }
    return huts
  }
}
