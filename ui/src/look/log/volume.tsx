import { useCallback } from 'react'
import { clockAt } from '../../components/log/times'
import { type Mark, sayBars, useTaking } from '../../components/log/volume'
import { cn } from '../../lib/cn'
import { num } from '../../lib/format'
import type { Bar } from '../../lib/log-lines'
import { bayer, Drawn, type Pen } from '../graph'

const ROWS = 30
/** Rows at the foot of a column that has an error in it. */
const FOOT = 3

/** How long one column is: "each minute", "each 12 hours". */
function eachOf(seconds: number): string {
  for (const [of, one] of [
    [86_400, 'day'],
    [3600, 'hour'],
    [60, 'minute'],
  ] as const) {
    const n = seconds / of
    if (n >= 1 && Number.isInteger(n)) return n === 1 ? `each ${one}` : `each ${String(n)} ${one}s`
  }
  return `each ${String(Math.round(seconds))} seconds`
}

/** How many lines over the time, in columns of gold, red at the foot where something went wrong.
 *  A press takes one column, a drag the ones it goes over; what is not taken turns grey. */
export function LookVolume({
  bars,
  marks,
  picked,
  onPick,
}: {
  bars: readonly Bar[]
  marks: readonly Mark[]
  picked: readonly [number, number] | null
  onPick: (between: [number, number] | null) => void
}) {
  const { box, dragging, over, setOver, lit, words, takes } = useTaking(bars, picked, onPick)
  const peak = Math.max(1, ...bars.map((b) => b.all))
  const chosen = lit.map((b) => b.from).join()
  const draw = useCallback(
    (pen: Pen, w: number) => {
      const some = new Set(chosen.split(','))
      const wide = w / Math.max(1, bars.length)
      bars.forEach((b, i) => {
        if (b.all === 0) return
        const x0 = Math.round(i * wide)
        const x1 = Math.max(x0 + 1, Math.round((i + 1) * wide) - 1)
        const on = chosen === '' || some.has(String(b.from))
        const high = Math.max(b.error > 0 ? FOOT + 1 : 2, Math.round((b.all / peak) * (ROWS - 2)))
        for (let k = 0; k < high - 1; k++)
          for (let x = x0; x < x1; x++) {
            const y = ROWS - 2 - k
            if (k < FOOT && b.error > 0) pen('bad', x, y)
            else if (!on) {
              if (bayer(x, y) < 0.2) pen('muted', x, y)
            } else if (bayer(x, y) < 0.35 + (0.5 * k) / high) pen('gold', x, y)
          }
        pen(on ? 'ink' : 'muted', x0, ROWS - 1 - high, x1 - x0)
      })
      pen('ink', 0, ROWS - 1, w)
    },
    [bars, chosen, peak],
  )
  const first = bars[0]
  const last = bars.at(-1)
  if (first === undefined || last === undefined) return null
  const span = last.to - first.from
  const place = (t: number) =>
    `${String(Math.min(100, Math.max(0, ((t - first.from) / span) * 100)))}%`
  const ends = Date.now() / 1000 - last.to < 90 ? 'Now' : clockAt(last.to)
  const hover = typeof over === 'number' && !dragging
  return (
    <figure className="m-0 cursor-crosshair touch-pan-y select-none" {...takes}>
      <figcaption className="mb-2 flex min-h-[18px] justify-between gap-x-4 text-muted-foreground text-note tabular-nums">
        <span className="flex-none">
          {`Lines ${eachOf(first.to - first.from)}`}
          {bars.some((b) => b.all > 0) && (
            <span className="max-rail:hidden">{`, ${num(peak)} at most`}</span>
          )}
        </span>
        <span
          className={cn(
            'min-w-0 truncate text-right',
            (words !== null || lit.length > 0) && 'text-foreground',
          )}
        >
          {words ?? (lit.length > 0 ? sayBars(lit) : 'Drag over it to choose a time')}
        </span>
      </figcaption>
      <div ref={box} className="relative">
        {hover && (
          <span
            aria-hidden="true"
            className="absolute inset-y-0 bg-pick"
            style={{
              left: `${String((over / bars.length) * 100)}%`,
              width: `${String(100 / bars.length)}%`,
            }}
          />
        )}
        <div className="relative">
          <Drawn
            rows={ROWS}
            label={`Lines over the time, at most ${num(peak)} in a column`}
            draw={draw}
          />
        </div>
      </div>
      {marks.length > 0 && (
        <div className="relative h-4">
          {marks.map((m) => (
            <button
              key={`${String(m.at)} ${m.label}`}
              type="button"
              aria-label={`${clockAt(m.at)}: ${m.label}`}
              className={cn(
                '-translate-x-1/2 absolute top-0 grid size-4 cursor-pointer place-items-center border-0 bg-transparent p-0 before:size-0.5 before:bg-current before:shadow-[0_-2px,0_2px,-2px_0,2px_0,0_-4px,0_4px,-4px_0,4px_0,-2px_-2px,2px_2px,-2px_2px,2px_-2px]',
                m.bad ? 'text-bad' : 'text-foreground',
              )}
              style={{ left: place(m.at) }}
              onPointerEnter={() => setOver(m)}
              onPointerLeave={() => setOver(null)}
              onClick={() => onPick([Math.floor(m.at - 60), Math.ceil(m.at + 120)])}
            />
          ))}
        </div>
      )}
      <p className="m-0 mt-1.5 flex justify-between text-axis text-muted-foreground tabular-nums">
        {[0, 1, 2, 3].map((q) => (
          <span key={q} className={cn(q % 2 === 1 && span > 80_000 && 'max-rail:hidden')}>
            {clockAt(first.from + (span * q) / 4)}
          </span>
        ))}
        <span>{ends}</span>
      </p>
    </figure>
  )
}
