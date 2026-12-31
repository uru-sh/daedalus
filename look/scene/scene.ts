// The place at the river's mouth: a lighthouse, a house with a window for each computer, a river.
//
//   const scene = new Scene(canvas, { place: 'wide', hour: 'day', computers: [true, true, false] })
//   scene.set({ computers: [true, true, true] })
//   scene.stop()
//
// The canvas takes the width of its parent, up to the width of the place, and shows the right part of
// it; the height is the place's own. One dot is 2 x 2 CSS px and never another size. The first
// picture stands still and takes its room before it is there, so nothing moves on the page. The river
// moves ten times a second, and not at all when the page is hidden, the picture is scrolled away, or
// the person asked for less movement. All pictures of a page share one graphics context.
import { drawHouse, type Place, type Window } from './house.ts'
import measures from './places.json' with { type: 'json' }
import { FRAGMENT, VERTEX } from './shader.ts'

export type { Window } from './house.ts'
/** `storm` and `stormnight` are the weather for "something is wrong". */
export type Hour = 'dawn' | 'day' | 'dusk' | 'night' | 'storm' | 'stormnight'
export type Where = 'home' | 'homes' | 'wide' | 'phone' | 'tall'

export interface Fade {
  /** The picture thins out to paper: at the left over so many dots, at the top from a row to a row,
   * and below the horizon from so many rows under it. */
  left?: number
  top?: [number, number]
  foot?: number
  /** Elements whose words the dots keep away from: none within 5 dots, all of
   * them again at `soft`. Of a link, a button or a list item it is the whole box. */
  words?: Element[]
  soft?: number
  /** How round the edge between several lines is. */
  round?: number
}

export interface Look {
  place: Where
  hour: Hour
  /** One for each computer, in the order of the Computers list: on, or not. */
  computers: boolean[]
  /** The lamp is the home as a whole: out when something needs the person. */
  lamp?: boolean
  /** A window onto a part of the place, in dots, instead of its right side at full height. */
  part?: { x: number; y: number; w: number; h: number }
  fade?: Fade
  /** Only the first picture. */
  still?: boolean
}

const DOT = 2
const FRAMES = 10
const PLACES = measures as unknown as Record<string, Place>

const INKS = {
  day: {
    sky: ['#1b1916', '#f7a900', '#ffe0a0', '#fbfaf6'],
    skyAt: [0, 0.42, 0.72, 1],
    land: ['#1b1916', '#fbfaf6'],
    landAt: [0, 0.92, 1],
    sun: '#f04a1c',
    grey: ['#8d877b', '#dcd7ca'],
  },
  night: {
    sky: ['#191a1f', '#f7a900', '#ffe7b5'],
    skyAt: [0, 0.72, 1.15, 1],
    land: ['#191a1f', '#8d877b', '#f4f1ea'],
    landAt: [0.11, 0.5, 1.05],
    sun: '#f7a900',
    grey: ['#6d6961', '#a19d94'],
  },
}

/** Where a place's two pictures are, so that a page can fetch them early. */
export const pictures = (place: Where, hour: Hour) => ({
  light: new URL(`./places/${place}-${hour}.light.webp`, import.meta.url).href,
  marks: new URL(`./places/${place}-${hour}.marks.webp`, import.meta.url).href,
})

export class Scene {
  private look: Look
  private picture: Picture | undefined
  private place: Place | undefined
  private name = ''
  private time = 0
  private timer = 0
  private seen = false
  private readonly calm = matchMedia('(prefers-reduced-motion: reduce)')
  private readonly watch: IntersectionObserver
  private readonly size: ResizeObserver
  /** The windows of the last picture, in dots of the place. */
  windows: Window[] = []

  /** `ready` runs after the first picture is there; `failed` when this browser cannot draw it. */
  constructor(
    readonly canvas: HTMLCanvasElement,
    look: Look,
    private readonly on: { ready?: () => void; failed?: (why: unknown) => void } = {},
  ) {
    this.look = look
    canvas.style.imageRendering = 'pixelated'
    this.watch = new IntersectionObserver((seen) => {
      this.seen = seen.at(-1)?.isIntersecting ?? false
      this.run()
    })
    this.size = new ResizeObserver(() => this.measure())
    this.watch.observe(canvas)
    if (canvas.parentElement) this.size.observe(canvas.parentElement)
    this.calm.addEventListener('change', this.run)
    document.addEventListener('visibilitychange', this.run)
    this.set({})
  }

  /** Something changed: another hour, a computer that woke, words of another length. */
  set(change: Partial<Look>) {
    this.look = { ...this.look, ...change }
    this.place = PLACES[`${this.look.place}-${this.look.hour}`]
    this.measure()
    void this.load()
  }

  stop() {
    clearInterval(this.timer)
    this.watch.disconnect()
    this.size.disconnect()
    this.calm.removeEventListener('change', this.run)
    document.removeEventListener('visibilitychange', this.run)
    this.picture?.free()
    this.picture = undefined
    this.look.still = true
  }

  /** The window under a point of the screen, with a little room around it. */
  at(clientX: number, clientY: number): Window | undefined {
    const box = this.canvas.getBoundingClientRect()
    const x = (clientX - box.left) / DOT + this.cut().x
    const y = (clientY - box.top) / DOT + this.cut().y
    return this.windows.find(
      (s) => x >= s.x - 2 && x < s.x + s.w + 2 && y >= s.y - 2 && y < s.y + s.h + 2,
    )
  }

  /** The part of the place that is on the page. */
  private cut() {
    const { w = 0, h = 0 } = this.place ?? {}
    const { part } = this.look
    if (part) return part
    const room = Math.ceil((this.canvas.parentElement?.clientWidth ?? 0) / DOT)
    const shown = Math.min(w, room)
    return { x: w - shown, y: 0, w: shown, h }
  }

  private measure() {
    const { w, h } = this.cut()
    const { canvas } = this
    if (!w) return
    if (canvas.width !== w) canvas.width = w
    if (canvas.height !== h) canvas.height = h
    canvas.style.width = `${w * DOT}px`
    canvas.style.height = `${h * DOT}px`
    this.draw()
  }

  private async load() {
    const { place, hour, computers } = this.look
    const name = `${place}-${hour} ${computers.map(Number).join('')}`
    if (name === this.name) return this.draw()
    this.name = name
    try {
      const [from, light, marks] = [
        this.place,
        ...(await Promise.all(Object.values(pictures(place, hour)).map(image))),
      ]
      if (this.name !== name || !from || !light || !marks) return
      const { windows, dots } = drawHouse(from, computers)
      const first = !this.picture
      this.picture?.free()
      this.picture = new Picture(from, light, marks, dots)
      this.windows = windows
      this.draw()
      this.run()
      if (first) this.on.ready?.()
    } catch (why) {
      this.on.failed?.(why)
    }
  }

  private draw(river = false) {
    const { picture, canvas, look } = this
    const { w, h, x, y } = this.cut()
    if (!picture || !w || !h) return
    if (!river) picture.keepClear(this.clear())
    picture.draw(canvas, {
      x,
      y,
      w,
      h,
      time: this.time,
      lamp: look.lamp !== false,
      night: this.place?.night ?? false,
      river,
    })
  }

  private readonly run = () => {
    clearInterval(this.timer)
    this.timer = 0
    if (!this.picture || !this.seen || this.look.still || document.hidden || this.calm.matches)
      return
    this.timer = window.setInterval(
      () =>
        requestAnimationFrame(() => {
          this.time += 0.05
          if (this.timer) this.draw(true)
        }),
      1000 / FRAMES,
    )
  }

  /** How much of the picture is left, one value for every 4 x 4 dots, 0 to 255. The words are measured
   * on the page. */
  private clear() {
    const { fade = {} } = this.look
    const { w, h } = this.cut()
    const across = Math.ceil(w / 4)
    const down = Math.ceil(h / 4)
    const values = new Uint8Array(across * down).fill(255)
    const { left = 0, top, foot, soft = 30, round = 6 } = fade
    const at = this.canvas.getBoundingClientRect()
    const lines = (fade.words ?? []).flatMap((element) => {
      const range = document.createRange()
      range.selectNodeContents(element)
      const boxes = element.matches('a, button, li')
        ? [element.getBoundingClientRect()]
        : [...range.getClientRects()]
      return boxes
        .filter((b) => b.width > 2)
        .map(
          (b) =>
            [
              (b.left - at.left) / DOT,
              (b.top - at.top) / DOT,
              (b.right - at.left) / DOT,
              (b.bottom - at.top) / DOT,
            ] as const,
        )
    })
    const horizon = this.place?.horizon ?? 0
    for (let j = 0; j < down; j++)
      for (let i = 0; i < across; i++) {
        const x = ((i + 0.5) * w) / across
        const y = ((j + 0.5) * h) / down
        let near = 0
        for (const [a, b, c, d] of lines) {
          const dx = Math.max(a - x, 0, x - c)
          const dy = Math.max(b - y, 0, y - d)
          near += Math.exp(-Math.hypot(dx, dy * 1.25) / round)
        }
        let f = near ? smooth(5, soft, -round * Math.log(near) + round * 0.35) : 1
        if (left) f *= smooth(0, left, x)
        if (top) f *= smooth(top[0], top[1], y)
        if (foot !== undefined) f *= 1 - smooth(horizon + foot, h - 3, y)
        values[j * across + i] = f * 255
      }
    return { values, across, down }
  }
}

const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)))
  return t * t * (3 - 2 * t)
}

async function image(src: string) {
  const picture = new Image()
  picture.src = src
  await picture.decode()
  return picture
}

// ---- drawing

interface Frame {
  x: number
  y: number
  w: number
  h: number
  time: number
  lamp: boolean
  night: boolean
  river: boolean
}

/** One place on the graphics card. */
class Picture {
  private readonly gl = engine().gl
  private readonly made: WebGLTexture[] = []
  private readonly light: WebGLTexture
  private readonly marks: WebGLTexture
  private readonly ours: WebGLTexture
  private readonly fade: WebGLTexture

  constructor(
    private readonly place: Place,
    light: HTMLImageElement,
    marks: HTMLImageElement,
    private readonly dots: Uint8Array<ArrayBuffer>,
  ) {
    const { gl } = this
    this.light = this.texture(gl.NEAREST, () =>
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB8, gl.RGB, gl.UNSIGNED_BYTE, light),
    )
    this.marks = this.texture(gl.NEAREST, () =>
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB8, gl.RGB, gl.UNSIGNED_BYTE, marks),
    )
    this.ours = this.texture(gl.NEAREST, () =>
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA8,
        place.w,
        place.h,
        0,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        this.dots,
      ),
    )
    this.fade = this.texture(gl.LINEAR, () => {})
  }

  private texture(filter: number, fill: () => void) {
    const { gl } = this
    const texture = newTexture(gl, filter, gl.CLAMP_TO_EDGE)
    fill()
    this.made.push(texture)
    return texture
  }

  keepClear({
    values,
    across,
    down,
  }: {
    values: Uint8Array<ArrayBuffer>
    across: number
    down: number
  }) {
    const { gl } = this
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, this.fade)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, across, down, 0, gl.RED, gl.UNSIGNED_BYTE, values)
  }

  draw(canvas: HTMLCanvasElement, { x, y, w, h, time, lamp, night, river }: Frame) {
    const { gl, place } = this
    const { surface, uniform, noise } = engine()
    const to = canvas.getContext('2d')
    if (!to || gl.isContextLost()) return
    if (surface.width < w) surface.width = w
    if (surface.height < h) surface.height = h
    gl.viewport(0, 0, w, h)
    ;[this.light, this.marks, this.ours, noise, this.fade].forEach((texture, i) => {
      gl.activeTexture(gl.TEXTURE0 + i)
      gl.bindTexture(gl.TEXTURE_2D, texture)
    })
    const inks = INKS[night ? 'night' : 'day']
    const one = (name: string, ...v: number[]) => {
      const at = uniform(name)
      if (v.length === 1) gl.uniform1f(at, v[0] as number)
      else if (v.length === 2) gl.uniform2fv(at, v)
      else if (v.length === 3) gl.uniform3fv(at, v)
      else gl.uniform4fv(at, v)
    }
    one('size', place.w, place.h)
    one('shown', w, h)
    one('from', x)
    one('down', y)
    for (const name of [
      'horizon',
      'F',
      'cx',
      'H',
      'sun',
      'glint',
      'near',
      'glintInk',
      'reach',
    ] as const)
      one(name, place[name])
    one('t', time)
    one('lampOn', Number(lamp))
    one('beam', Number(place.beam))
    one('night', Number(night))
    one('lamp', place.light[0] ?? 0, place.light[1] ?? 0)
    one('skyInks', inks.sky.length)
    one('landInks', inks.land.length)
    inks.sky.forEach((ink, i) => one(`sky${i}`, ...rgb(ink)))
    inks.land.forEach((ink, i) => one(`land${i}`, ...rgb(ink)))
    inks.grey.forEach((ink, i) => one(`grey${i + 1}`, ...rgb(ink)))
    one('sunInk', ...rgb(inks.sun))
    one('gold', ...rgb('#f7a900'))
    one('skyAt', ...inks.skyAt)
    one('landAt', ...inks.landAt)

    // Only the river moves, so only the river is drawn again.
    const top = river ? Math.max(0, place.horizon - y) : 0
    if (top >= h) return
    gl.enable(gl.SCISSOR_TEST)
    gl.scissor(0, 0, w, h - top)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    to.clearRect(0, top, w, h - top)
    to.drawImage(surface, 0, surface.height - h + top, w, h - top, 0, top, w, h - top)
  }

  free() {
    for (const texture of this.made) this.gl.deleteTexture(texture)
  }
}

const rgb = (ink: string) => [1, 3, 5].map((i) => Number.parseInt(ink.slice(i, i + 2), 16) / 255)

function newTexture(gl: WebGL2RenderingContext, filter: number, wrap: number) {
  const texture = gl.createTexture()
  gl.activeTexture(gl.TEXTURE0)
  gl.bindTexture(gl.TEXTURE_2D, texture)
  for (const key of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER])
    gl.texParameteri(gl.TEXTURE_2D, key, filter)
  for (const key of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T])
    gl.texParameteri(gl.TEXTURE_2D, key, wrap)
  return texture
}

interface Engine {
  gl: WebGL2RenderingContext
  surface: HTMLCanvasElement
  noise: WebGLTexture
  uniform: (name: string) => WebGLUniformLocation | null
}

let running: Engine | undefined

/** The one graphics context of the page. Throws where the browser has none. */
function engine(): Engine {
  if (running) return running
  const surface = document.createElement('canvas')
  const gl = surface.getContext('webgl2', {
    alpha: true,
    antialias: false,
    powerPreference: 'low-power',
  })
  if (!gl) throw new Error('this browser has no WebGL 2')
  const program = gl.createProgram()
  for (const [kind, source] of [
    [gl.VERTEX_SHADER, VERTEX],
    [gl.FRAGMENT_SHADER, FRAGMENT],
  ] as const) {
    const shader = gl.createShader(kind)
    if (!shader) throw new Error('no shader')
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    gl.attachShader(program, shader)
  }
  gl.linkProgram(program)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS))
    throw new Error(gl.getProgramInfoLog(program) ?? 'no program')
  // biome-ignore lint/correctness/useHookAtTopLevel: a WebGL call, not a hook of React
  gl.useProgram(program)
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
  gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE)
  ;['light', 'marks', 'ours', 'noise', 'clear'].forEach((name, i) =>
    gl.uniform1i(gl.getUniformLocation(program, name), i),
  )
  const noise = newTexture(gl, gl.LINEAR, gl.REPEAT)
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, 256, 256, 0, gl.RED, gl.UNSIGNED_BYTE, grain())
  const known = new Map<string, WebGLUniformLocation | null>()
  const uniform = (name: string) => {
    if (!known.has(name)) known.set(name, gl.getUniformLocation(program, name))
    return known.get(name) ?? null
  }
  running = { gl, surface, noise, uniform }
  return running
}

/** The same 256 x 256 random values everywhere. */
function grain() {
  const values = new Uint8Array(65536)
  for (let y = 0; y < 256; y++)
    for (let x = 0; x < 256; x++) {
      let v = (Math.imul(x, 374761393) + Math.imul(y, 668265263)) | 0
      v = Math.imul(v ^ (v >>> 15), 0x2c1b3c6d)
      v = Math.imul(v ^ (v >>> 12), 0x297a2d39)
      values[y * 256 + x] = (v ^ (v >>> 15)) >>> 24
    }
  return values
}
