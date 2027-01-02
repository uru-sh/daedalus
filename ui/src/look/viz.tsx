import type { ReactNode } from 'react'
import type { Column, Day } from '../components/viz'
import { cn } from '../lib/cn'
import { bayer, Drawn, Level, type Pen } from './graph'

// The charts of components/viz in dots of 2 px. A mark is gold and ends in ink; vermilion is only what
// failed, and the words beside it always say the same.

/** One part of a chart for each reading under the pointer, with what it says. */
function Reads({ says }: { says: readonly string[] }) {
  return (
    <div className="absolute inset-0 flex">
      {says.map((title, i) => (
        <span
          // biome-ignore lint/suspicious/noArrayIndexKey: two days can say the same.
          key={i}
          data-tip-now=""
          title={title}
          className="min-w-0 flex-1 hover:bg-foreground/8"
        />
      ))}
    </div>
  )
}

/** How much of something. Nothing known is open dots alone. */
export function DotProgress({
  pct,
  active,
  className,
}: {
  pct: number | null
  active?: boolean | undefined
  className?: string | undefined
}) {
  return (
    <span className={cn('block w-full min-w-0', className)}>
      <Level
        full={pct === null ? null : Math.max(0, Math.min(1, pct / 100))}
        off={active === false}
      />
    </span>
  )
}

/** Something at a steady beat, scaled to its own highest. */
export function DotTrend({
  values,
  height,
  say,
}: {
  values: readonly number[]
  height: number
  say?: ((value: number, index: number) => string) | undefined
}) {
  const max = Math.max(...values, 0.0001)
  const parts = Math.min(values.length, 96)
  return (
    <div className="relative select-none">
      <Drawn
        rows={Math.round(height / 2)}
        draw={(pen, w) => {
          const rows = Math.round(height / 2)
          line(
            pen,
            w,
            rows,
            values,
            (v) => Math.round((rows - 2) * (1 - Math.max(0, v) / max)),
            true,
          )
          pen('ink', 0, rows - 1, w)
        }}
      />
      {say !== undefined && (
        <Reads
          says={Array.from({ length: parts }, (_, n) => {
            const i = Math.round((n / (parts - 1)) * (values.length - 1))
            return say(values[i] ?? 0, i)
          })}
        />
      )}
    </div>
  )
}

/** A line one dot thick, with gold under it that thins toward the foot. */
function line(
  pen: Pen,
  w: number,
  rows: number,
  values: readonly number[],
  row: (v: number) => number,
  filled: boolean,
) {
  let was: number | null = null
  for (let x = 0; x < w; x++) {
    const t = (x / Math.max(1, w - 1)) * (values.length - 1)
    const i = Math.floor(t)
    const a = values[i] ?? 0
    const y = row(a + ((values[i + 1] ?? a) - a) * (t - i))
    if (filled)
      for (let k = y + 1; k < rows - 1; k++)
        if (bayer(x, k) < 0.95 - ((k - y) / (rows - y)) * 0.85) pen('gold', x, k)
    pen('ink', x, Math.min(y, was ?? y), 1, Math.abs(y - (was ?? y)) + 1)
    was = y
  }
}

/** The shape of a short series, in its own band; one that hardly moves is flat. */
export function DotSpark({ values }: { values: readonly number[] }) {
  const lo = Math.min(...values)
  const hi = Math.max(...values)
  const mid = (lo + hi) / 2
  const flat = mid === 0 || (hi - lo) / Math.abs(mid) < 0.02
  return (
    <span className="mt-1.5 block w-full min-w-12 max-w-36 self-start">
      <Drawn
        rows={9}
        draw={(pen, w) =>
          line(
            pen,
            w,
            9,
            values,
            (v) => (flat ? 4 : Math.round(8 * (1 - (v - lo) / (hi - lo)))),
            false,
          )
        }
      />
    </span>
  )
}

/** A series in buckets: gold with an ink top, what failed at the foot. */
export function DotColumns({
  points,
  height,
  says,
}: {
  points: readonly Column[]
  height: number
  says: readonly string[]
}) {
  const rows = Math.round(height / 2)
  const n = points.length
  const max = Math.max(...points.map((p) => p.value), 0.0001)
  return (
    // A few columns stay slim; a month of them fills the line.
    <div className="relative select-none" style={n < 10 ? { maxWidth: n * 34 } : undefined}>
      <Drawn
        rows={rows}
        draw={(pen, w) => {
          points.forEach((p, i) => {
            const x0 = Math.round((i * w) / n)
            const wide = Math.max(1, Math.round(((i + 1) * w) / n) - x0 - (w / n > 4 ? 2 : 1))
            if (p.value <= 0) return
            const high = Math.max(1, Math.round((p.value / max) * (rows - 3)))
            const failed = Math.min(Math.max(p.failed ?? 0, 0), p.value)
            const bad = failed === 0 ? 0 : Math.max(1, Math.round((failed / p.value) * high))
            for (let y = 0; y < high; y++) {
              const at = rows - 2 - y
              if (y === high - 1) pen(bad === high ? 'bad' : 'ink', x0, at, wide)
              else if (y < bad) pen('bad', x0, at, wide)
              else
                for (let x = x0; x < x0 + wide; x++)
                  if (bayer(x, at) < 0.95 - ((high - 1 - y) / rows) * 0.8) pen('gold', x, at)
            }
          })
          pen('ink', 0, rows - 1, w)
        }}
      />
      <Reads says={says} />
    </div>
  )
}

/** How each day went. Red at the top is trouble, all of it red is a day that failed. */
export function DotDays({
  days,
  inline,
  label,
}: {
  days: readonly Day[]
  inline: boolean
  label: string
}) {
  const rows = inline ? 9 : 12
  return (
    <div className={cn('relative select-none', inline ? 'w-[170px]' : 'w-full')}>
      <Drawn
        rows={rows}
        label={label}
        draw={(pen, w) =>
          days.forEach((d, i) => {
            const x0 = Math.round((i * w) / days.length)
            const wide = Math.max(1, Math.round(((i + 1) * w) / days.length) - x0 - 1)
            if (d.state === 'none') {
              for (let y = 1; y < rows; y += 2)
                for (let x = x0 + (y % 4 === 1 ? 0 : 1); x < x0 + wide; x += 2) pen('muted', x, y)
              return
            }
            const top = d.state === 'ok' ? 0 : d.state === 'warn' ? 3 : Math.round(rows * 0.6)
            if (top > 0) pen('bad', x0, 0, wide, top)
            pen('gold', x0, top === 0 ? 0 : top + 1, wide, rows - (top === 0 ? 0 : top + 1))
          })
        }
      />
      <Reads says={days.map((d) => (d.note === undefined ? d.label : `${d.label}: ${d.note}`))} />
    </div>
  )
}

/* ── what a whole is made of ──────────────────────────────────────────── */

/** Told apart by pattern, not by colour. The last is the empty rest. */
const FILLS: readonly { ink: 'gold' | 'ink' | 'muted'; at: (x: number, y: number) => boolean }[] = [
  { ink: 'gold', at: () => true },
  { ink: 'gold', at: (x, y) => (x + y) % 2 === 1 },
  { ink: 'ink', at: (x, y) => (x + y) % 3 !== 0 },
  { ink: 'gold', at: (x, y) => x % 2 === 0 && y % 2 === 0 },
  { ink: 'ink', at: (x, y) => x % 4 === y % 4 },
]
const REST: (typeof FILLS)[number] = {
  ink: 'muted',
  at: (x, y) => (x % 4 === 0 && y % 4 === 1) || (x % 4 === 2 && y % 4 === 3),
}
const fillOf = (i: number, n: number) => (i < n ? FILLS[i % FILLS.length] : undefined) ?? REST

function spread(pen: Pen, of: (typeof FILLS)[number], x0: number, x1: number, rows: number) {
  for (let y = 0; y < rows; y++) for (let x = x0; x < x1; x++) if (of.at(x, y)) pen(of.ink, x, y)
}

export function DotParts({
  parts,
  whole,
  rest,
}: {
  parts: readonly { label: string; value: number; display: string }[]
  whole: number
  rest?: { label: string; display: string } | undefined
}) {
  const key: readonly { label: string; display: string }[] =
    rest === undefined ? parts : [...parts, rest]
  return (
    <div className="flex flex-col gap-3">
      <div className="relative select-none">
        <Drawn
          rows={8}
          draw={(pen, w) => {
            let x0 = 0
            parts.forEach((p, i) => {
              const x1 = Math.min(w, x0 + Math.max(2, Math.round((p.value / whole) * w)))
              spread(pen, fillOf(i, parts.length), x0, x1 - 1, 8)
              pen('ink', x1 - 1, 0, 1, 8)
              x0 = x1
            })
            spread(pen, REST, x0, w, 8)
          }}
        />
        <div className="absolute inset-0 flex">
          {parts.map((p) => (
            <span
              key={p.label}
              data-tip-now=""
              className="min-w-1"
              style={{ width: `${String((p.value / whole) * 100)}%` }}
              title={`${p.label}: ${p.display}`}
            />
          ))}
        </div>
      </div>
      <ul className="m-0 flex list-none flex-wrap gap-x-[22px] gap-y-1.5 p-0 text-note">
        {key.map((p, i) => (
          <li key={p.label} className="inline-flex items-center gap-2">
            <span className="block w-3 flex-none">
              <Drawn rows={6} draw={(pen) => spread(pen, fillOf(i, parts.length), 0, 6, 6)} />
            </span>
            {p.label} {p.display}
          </li>
        ))}
      </ul>
    </div>
  )
}

/* ── figures ──────────────────────────────────────────────────────────── */

/** Figures read across: each as wide as it is, and on a phone in the columns the caller gives. */
export const FIGURES = 'flex flex-wrap gap-x-11 gap-y-6 max-rail:grid max-rail:gap-x-5'

/** 32 for a figure; what is longer than one is words, and stands smaller. */
export const figureSize = (value: ReactNode): string => {
  const long = typeof value === 'string' ? value.length : 0
  if (long > 24) return 'text-section'
  if (long > 11) return 'font-light text-[20px] leading-9 tracking-[-0.015em]'
  return 'font-light text-[32px] leading-9 tracking-[-0.03em] max-rail:text-[28px]'
}
