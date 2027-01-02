// The charts (rules in ./index.ts). Ink on the page: colour is only for what failed or is refused.
import type { ReactNode } from 'react'
import { cn } from '../../lib/cn'
import { num } from '../../lib/format'
import type { Tone } from '../../lib/tone'
import { DotDays, DotParts, DotProgress, DotSpark, DotTrend } from '../../look/viz'
import { EMPTY } from '../tokens'

/* ── one bar ──────────────────────────────────────────────────────────── */

/**
 * How much of something: 4px, ink. Nothing known draws the empty track.
 * `active={false}` is work that stands still, and its bar is grey.
 */
export function Progress({
  pct,
  active,
  className,
}: {
  pct: number | null
  tone?: Tone
  active?: boolean
  className?: string
}) {
  return <DotProgress pct={pct} active={active} className={className} />
}

/** What a whole is made of: one 28px bar in greys, dark to light, and a line that names each part. */
export function Parts({
  parts,
  total,
  rest,
}: {
  parts: { label: string; value: number; display: string }[]
  /** The whole, when it is more than the parts: the rest stays empty. */
  total?: number
  /** What the empty part is, by name. */
  rest?: { label: string; display: string }
}) {
  const whole = Math.max(total ?? 0, ...[parts.reduce((n, p) => n + p.value, 0)], 0.0001)
  return <DotParts parts={parts} whole={whole} rest={rest} />
}

/* ── the biggest ──────────────────────────────────────────────────────── */

type BarItem = { label: string; value: number; display?: string; tone?: Tone }

/**
 * Which of these is the big one: name left, figure right, a bar under both. Scaled to the largest, not
 * to a sum: the list is the top of a longer one.
 */
export function BarList({
  items,
  tone,
  max,
  empty = 'Nothing yet',
}: {
  items: readonly BarItem[]
  tone?: Tone
  /** The scale, for bars compared across lists. */
  max?: number
  empty?: string
}) {
  if (items.length === 0) return <p className={EMPTY}>{empty}</p>
  const ceiling = max ?? Math.max(...items.map((i) => i.value), 0.0001)
  return (
    <ul className="m-0 flex list-none flex-col gap-2.5 p-0">
      {items.map((i, n) => (
        // Two rows can share a label (two processes of one name) and are still two rows.
        <li key={`${i.label}#${String(n)}`} className="flex min-w-0 flex-col gap-1.5">
          <span className="flex min-w-0 items-baseline justify-between gap-3 text-ui">
            <span className="min-w-0 truncate" title={i.label}>
              {i.label}
            </span>
            <span className="flex-none text-muted-foreground tabular-nums">
              {i.display ?? num(i.value)}
            </span>
          </span>
          <Progress pct={(i.value / ceiling) * 100} tone={i.tone ?? tone} />
        </li>
      ))}
    </ul>
  )
}

/**
 * A row of the biggest with its story: the same name, figure and bar, then what the bar cannot say.
 * `note` answers what a bare name is; `badges` are states that change what the figure means.
 */
export function RankRow({
  name,
  note = null,
  badges = [],
  value,
  max,
  meta,
}: {
  name: string
  note?: string | null
  badges?: readonly { text: string; tone: 'warn' | 'muted'; why?: string }[]
  value: number
  max: number
  meta: ReactNode
}) {
  return (
    <li className="flex min-w-0 flex-col gap-1.5 py-1.5">
      <span className="flex min-w-0 items-baseline justify-between gap-3 text-ui">
        <span className="flex min-w-0 items-baseline gap-2">
          <span
            className={cn(
              'min-w-0 truncate font-semibold',
              note !== null && 'cursor-help border-border border-b border-dotted',
            )}
            title={note ?? name}
          >
            {name}
          </span>
          {badges.map((b) => (
            <em
              key={b.text}
              className={cn(
                'flex-none not-italic text-note',
                b.tone === 'muted' ? 'text-muted-foreground' : 'text-warning-ink',
              )}
              title={b.why ?? note ?? undefined}
            >
              {b.text}
            </em>
          ))}
        </span>
        <span className="flex-none tabular-nums">{num(value)}</span>
      </span>
      <Progress pct={(value / Math.max(max, 0.0001)) * 100} />
      {meta !== null && (
        <span className="flex min-w-0 flex-wrap gap-x-1.5 text-note text-muted-foreground tabular-nums [&>span+span]:before:mr-1.5 [&>span+span]:before:content-['·']">
          {meta}
        </span>
      )}
    </li>
  )
}

/* ── over time ────────────────────────────────────────────────────────── */

/** Something read at a steady beat: a line in ink over a faint area, on a base line. */
export function Trend({
  values,
  height = 72,
  empty = 'Nothing yet',
  say,
}: {
  values: number[]
  tone?: Tone
  height?: number
  empty?: string
  /** What it was at one of them, said where the pointer is. */
  say?: (value: number, index: number) => string
}) {
  if (values.length < 2) return <p className={EMPTY}>{empty}</p>
  return <DotTrend values={values} height={height} say={say} />
}

/**
 * The shape of a short series, scaled to its own band: a steady 83 MB is a flat line, not a full box.
 * A band under 2% of its middle is noise, and is drawn flat.
 */
export function Spark({
  values,
}: {
  values: number[]
  tone?: Tone
  width?: number
  height?: number
}) {
  if (values.length < 2) return null
  return <DotSpark values={values} />
}

export type Day = { label: string; state: 'ok' | 'warn' | 'bad' | 'none'; note?: string }

/** Thirty days, one mark each: how it went, oldest first. `inline` is the row's size. */
export function Days({ days, inline = false }: { days: Day[]; inline?: boolean }) {
  return <DotDays days={days} inline={inline} label={dayWords(days)} />
}

function dayWords(days: Day[]): string {
  const off = days.filter((d) => d.state === 'bad' || d.state === 'warn').length
  return off === 0
    ? `${String(days.length)} days, all fine`
    : `${String(days.length)} days, ${String(off)} with trouble`
}
