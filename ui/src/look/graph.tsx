import { useLayoutEffect, useRef, useState } from 'react'
import { useResolvedScheme } from '../lib/scheme'

// Figures in dots of 2 px, each one a whole one: how full something is, and a line over some hours.

const DOT = 2
const BAYER = [
  0, 32, 8, 40, 2, 34, 10, 42, 48, 16, 56, 24, 50, 18, 58, 26, 12, 44, 4, 36, 14, 46, 6, 38, 60, 28,
  52, 20, 62, 30, 54, 22, 3, 35, 11, 43, 1, 33, 9, 41, 51, 19, 59, 27, 49, 17, 57, 25, 15, 47, 7,
  39, 13, 45, 5, 37, 63, 31, 55, 23, 61, 29, 53, 21,
]
/** Which dots of an even tone are there, 0 to 1. */
export const bayer = (x: number, y: number): number =>
  ((BAYER[(y % 8) * 8 + (x % 8)] ?? 0) + 0.5) / 64

export type Pen = (
  ink: 'ink' | 'gold' | 'muted' | 'bad',
  x: number,
  y: number,
  w?: number,
  h?: number,
) => void

/** Drawn again when its place gets another width and when the page turns light or dark. */
export function Drawn({
  rows,
  label,
  draw,
}: {
  rows: number
  label?: string
  draw: (pen: Pen, w: number) => void
}) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [room, setRoom] = useState(0)
  const scheme = useResolvedScheme('system')
  useLayoutEffect(() => {
    const box = canvas.current?.parentElement
    if (box == null) return
    const measure = () => setRoom(Math.floor(box.clientWidth / DOT))
    measure()
    const size = new ResizeObserver(measure)
    size.observe(box)
    return () => size.disconnect()
  }, [])
  // biome-ignore lint/correctness/useExhaustiveDependencies: the inks are the page's, read as it draws.
  useLayoutEffect(() => {
    const c = canvas.current
    const g = c?.getContext('2d')
    if (c == null || g == null || room === 0) return
    c.width = room
    c.height = rows
    const said = getComputedStyle(document.documentElement)
    const of = (name: string) => resolve(c, said.getPropertyValue(name))
    const inks = { ink: of('--ink'), gold: of('--gold'), muted: of('--muted'), bad: of('--bad') }
    draw((ink, x, y, w = 1, h = 1) => {
      g.fillStyle = inks[ink]
      g.fillRect(x, y, w, h)
    }, room)
  }, [room, rows, draw, scheme, document.documentElement.dataset.theme])
  return (
    <canvas
      ref={canvas}
      {...(label === undefined ? { 'aria-hidden': true } : { role: 'img', 'aria-label': label })}
      className="block [image-rendering:pixelated]"
      style={{ width: room * DOT, height: rows * DOT }}
    />
  )
}

/** `light-dark()` as the one colour it is here: a canvas knows no other. */
function resolve(at: HTMLElement, colour: string): string {
  const was = at.style.color
  at.style.color = colour
  const now = getComputedStyle(at).color
  at.style.color = was
  return now
}

/** How full, 0 to 1: gold up to one line of ink, then open dots. Asleep it is grey; not known, all open. */
export function Level({ full, off = false }: { full: number | null; off?: boolean }) {
  return (
    <Drawn
      rows={4}
      draw={(pen, w) => {
        const end = full === null ? -1 : Math.min(w - 1, Math.round(w * full))
        for (let y = 0; y < 4; y++)
          for (let x = 0; x < w; x++)
            if (x < end) {
              if (!off) pen('gold', x, y)
              else if ((x + y) % 2) pen('muted', x, y)
            } else if ((x % 4 === 0 && y === 1) || (x % 4 === 2 && y === 3)) pen('muted', x, y)
        if (end >= 0) pen('ink', end, 0, 1, 4)
      }}
    />
  )
}

/** Per cents over some hours, the oldest first; a gap is where nothing was read. */
export function Graph({
  values,
  rows = 48,
  marks = [50],
  label,
}: {
  values: readonly (number | null)[]
  rows?: number
  marks?: readonly number[]
  label: string
}) {
  return (
    <div className="relative">
      {marks.map((m) => (
        <small
          key={m}
          className="absolute right-0 bg-background pl-1.5 text-axis text-muted-foreground"
          style={{ top: Math.round((rows - 2) * (1 - m / 100)) * DOT - 17 }}
        >
          {m}%
        </small>
      ))}
      <Drawn
        rows={rows}
        label={label}
        draw={(pen, w) => {
          const row = (v: number) =>
            Math.round((rows - 2) * (1 - Math.min(100, Math.max(0, v)) / 100))
          const at = (x: number): number | null => {
            const t = (x / Math.max(1, w - 1)) * (values.length - 1)
            const i = Math.floor(t)
            const a = values[i] ?? null
            const b = values[Math.min(values.length - 1, i + 1)] ?? null
            return a === null || b === null ? null : a + (b - a) * (t - i)
          }
          let was: number | null = null
          for (let x = 0; x < w; x++) {
            const v = at(x)
            if (v === null) {
              was = null
              continue
            }
            const y = row(v)
            for (let k = y + 1; k < rows - 1; k++)
              if (bayer(x, k) < 0.95 - ((k - y) / (rows - y)) * 0.85) pen('gold', x, k)
            const from = Math.min(y, was ?? y)
            pen('ink', x, from, 1, Math.abs(y - (was ?? y)) + 1)
            was = y
          }
          for (const m of marks) for (let x = 0; x < w; x += 4) pen('muted', x, row(m))
          pen('ink', 0, rows - 1, w)
        }}
      />
    </div>
  )
}
