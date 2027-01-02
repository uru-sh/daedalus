// Columns: a series in buckets, what failed drawn as the foot of the same column.
import { num } from '../../lib/format'
import type { Tone } from '../../lib/tone'
import { DotColumns } from '../../look/viz'
import { EMPTY } from '../tokens'

export type Column = {
  label: string
  value: number
  /** The tip's reading. Without one it is the value, and the failures when there are any. */
  display?: string
  /** How much of `value` failed. At the foot, so failures compare on one base line. */
  failed?: number
}

function columnText(p: Column, failed: number): string {
  if (p.display !== undefined) return p.display
  return failed > 0 ? `${num(p.value)}, ${num(failed)} failed` : num(p.value)
}

/** 96 high; 120 for a page's main chart, 72 beside another. */
export function Columns({
  points,
  height = 96,
  empty = 'Nothing yet',
}: {
  points: Column[]
  tone?: Tone
  height?: number
  empty?: string
}) {
  if (points.length === 0) return <p className={EMPTY}>{empty}</p>
  return (
    <DotColumns
      points={points}
      height={height}
      says={points.map((p) => `${p.label}: ${columnText(p, Math.max(p.failed ?? 0, 0))}`)}
    />
  )
}
