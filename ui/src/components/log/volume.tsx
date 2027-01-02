import { type MouseEvent, type PointerEvent, useRef, useState } from 'react'
import { num } from '../../lib/format'
import type { Bar } from '../../lib/log-lines'
import { useEsc } from '../esc'
import { clockAt } from './times'

/** Something that happened in this time: an update, a deploy, a restart. */
export type Mark = { at: number; label: string; bad: boolean }

const plural = (n: number, one: string) => `${num(n)} ${one}${n === 1 ? '' : 's'}`
export const sayBar = (b: Bar): string =>
  [
    `${clockAt(b.from)}: ${plural(b.all, 'line')}`,
    b.error > 0 ? plural(b.error, 'error') : null,
    b.warn > 0 ? plural(b.warn, 'warning') : null,
  ]
    .filter((x) => x !== null)
    .join(', ')

/** Several bars in words: their time, and what is in them together. */
export const sayBars = (some: readonly Bar[]): string => {
  const first = some[0]
  const last = some.at(-1)
  if (first === undefined || last === undefined) return ''
  if (first === last) return sayBar(first)
  const add = (n: (b: Bar) => number) => some.reduce((a, b) => a + n(b), 0)
  const all = sayBar({
    ...first,
    all: add((b) => b.all),
    error: add((b) => b.error),
    warn: add((b) => b.warn),
  })
  return all.replace(clockAt(first.from), `${clockAt(first.from)} to ${clockAt(last.to)}`)
}

/** Taking a part of the bars: where the pointer is, what a drag went over, what that says. */
export function useTaking(
  bars: readonly Bar[],
  picked: readonly [number, number] | null,
  onPick: (between: [number, number] | null) => void,
) {
  const box = useRef<HTMLDivElement>(null)
  // Where a drag began and where it is, in bars.
  const [drag, setDrag] = useState<[number, number] | null>(null)
  const [over, setOver] = useState<number | Mark | null>(null)
  const dragging = drag !== null
  useEsc(dragging || picked !== null, () => (dragging ? setDrag(null) : onPick(null)))
  const at = (e: PointerEvent): number => {
    const r = box.current?.getBoundingClientRect()
    if (r === undefined || r.width === 0) return 0
    const i = Math.floor(((e.clientX - r.left) / r.width) * bars.length)
    return Math.min(bars.length - 1, Math.max(0, i))
  }
  // The bars are counted anew as time goes, so one is in what was taken when its middle is.
  const taken = (b: Bar): boolean =>
    picked !== null && (b.from + b.to) / 2 >= picked[0] && (b.from + b.to) / 2 < picked[1]
  const reach = (i: number): boolean =>
    drag !== null && i >= Math.min(...drag) && i <= Math.max(...drag)
  const lit = bars.filter((b, i) => (dragging ? reach(i) : taken(b)))
  const overBar = typeof over === 'number' ? bars[over] : undefined
  const words =
    over !== null && typeof over === 'object'
      ? `${clockAt(over.at)}: ${over.label}`
      : dragging
        ? sayBars(lit)
        : overBar !== undefined
          ? sayBar(overBar)
          : null
  const takes = {
    // Else a drag over the words marks them.
    onMouseDown: (e: MouseEvent) => e.button === 0 && e.preventDefault(),
    onPointerDown: (e: PointerEvent) => {
      if (e.button !== 0 || (e.target as Element).closest('button') !== null) return
      e.currentTarget.setPointerCapture(e.pointerId)
      setDrag([at(e), at(e)])
    },
    onPointerMove: (e: PointerEvent) => {
      if ((e.target as Element).closest('button') !== null) return
      const i = at(e)
      setOver(i)
      if (drag !== null && drag[1] !== i) setDrag([drag[0], i])
    },
    onPointerLeave: () => setOver(null),
    onPointerCancel: () => setDrag(null),
    onPointerUp: () => {
      if (drag === null) return
      setDrag(null)
      const a = bars[Math.min(...drag)]
      const b = bars[Math.max(...drag)]
      if (a === undefined || b === undefined) return
      onPick(a === b && taken(a) ? null : [Math.floor(a.from), Math.ceil(b.to)])
    },
  }
  return { box, dragging, over, setOver, reach, lit, words, takes }
}
