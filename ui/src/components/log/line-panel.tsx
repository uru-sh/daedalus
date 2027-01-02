import { useMemo, useState } from 'react'
import { copyText } from '../../lib/copy-text'
import type { Line } from '../../lib/log-format'
import { type LevelPick, type Pick1, partOf, secondsOf, type Told } from '../../lib/log-lines'
import type { LogSource } from '../../lib/log-source'
import { useLines } from './read'

/** Values that differ from line to line: nothing to choose the others by. */
export const OWN =
  /^(ts|time|timestamp|date|msg|message|err|error|ms|took|duration|path|RequestPath|id|caller)$/i

export type Narrow = {
  onLevels: (levels: LevelPick[]) => void
  onPicks: (picks: Pick1[]) => void
  picks: readonly Pick1[]
  onFind: (find: string) => void
  onAround: (between: [number, number]) => void
}

/** Words that are in the line as it was written: a composed one shares only parts with it. */
export function findable(row: Told): string {
  const part = partOf(row.say)
  if (row.line.includes(part)) return part
  return part
    .split(/\s+/)
    .reduce((a, b) => (row.line.includes(b) && b.length > a.length ? b : a), '')
}

/** The few lines before and after, from the same log, whatever the page is narrowed to; null is none. */
export function useAround(row: Told, source: LogSource): Line[] | 'reading' | null {
  const at = secondsOf(row.atNs)
  const ask = useMemo(
    () => ({
      source,
      window: '1h',
      filter: '',
      between: [Math.floor(at) - 120, Math.min(Math.ceil(at) + 5, now())] as [number, number],
    }),
    [source, at],
  )
  const { lines, state } = useLines(ask, false)
  const mine = lines.findIndex((l) => l.atNs === row.atNs)
  if (state === 'reading' && lines.length === 0) return 'reading'
  if (mine < 0) return null
  const near = lines.slice(Math.max(0, mine - 3), mine + 4).reverse()
  return near.length < 2 ? null : near
}

const now = () => Math.floor(Date.now() / 1000) - 3

export function useCopied(text: string): [boolean, () => void] {
  const [done, set] = useState<string | null>(null)
  return [
    done === text,
    () =>
      void copyText(text).then(
        () => set(text),
        () => set(null),
      ),
  ]
}
