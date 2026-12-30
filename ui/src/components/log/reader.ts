import { useDeferredValue, useEffect, useMemo, useRef, useState } from 'react'
import { sum } from '../../lib/log-counts'
import { groupLogs } from '../../lib/log-format'
import {
  barsOf,
  folded,
  type LevelPick,
  levelsOf,
  type Pick1,
  passes,
  repeats,
  told,
} from '../../lib/log-lines'
import { LOG_RANGES, type LogRange, type LogSource } from '../../lib/log-source'
import { useMarks } from './marks'
import { useCounts, useLines } from './read'

// What the reader of a log holds, whatever it looks like: what is asked, what came, how it is
// narrowed, and which line is open.

/** What is looked at: how far back, for what, and how it is narrowed. */
export type Look = {
  range: LogRange
  find: string
  levels: readonly LevelPick[]
  between: readonly [number, number] | null
}
/** Repeats are counted over at least this many lines, when there are as many. */
const ENOUGH = 1000

export type Reading = {
  source: LogSource
  look: Look
  onLook: (look: Partial<Look>) => void
  live: boolean
  onLive: (live: boolean) => void
}

export function useReader({ source, look, onLook, live, onLive }: Reading) {
  const [text, setText] = useState(look.find)
  const [picks, setPicks] = useState<Pick1[]>([])
  const [view, setView] = useState<'lines' | 'repeats'>('lines')
  const [open, setOpen] = useState<number | string | null>(null)

  // What is typed is looked for when the typing rests.
  useEffect(() => setText(look.find), [look.find])
  const find = useRef(onLook)
  find.current = onLook
  useEffect(() => {
    if (text === look.find) return
    const t = setTimeout(() => find.current({ find: text }), 350)
    return () => clearTimeout(t)
  }, [text, look.find])

  const at = JSON.stringify([source, look])
  const ask = useMemo(() => {
    const [s, l] = JSON.parse(at) as [LogSource, Look]
    return {
      source: s,
      window: l.range,
      filter: l.find,
      between: l.between as [number, number] | null,
      levels: levelsOf(l.levels),
    }
  }, [at])
  // The bars stay whole while a part of them is looked at, and so do the levels.
  const wide = useMemo(() => ({ ...ask, between: null, levels: [] }), [ask])
  const read = useLines(ask, live)
  const counts = useCounts(wide, live)
  const near = useCounts(ask.between === null ? wide : { ...ask, levels: [] }, false)

  const lines = useDeferredValue(read.lines)
  const rows = useMemo(() => groupLogs(lines).map(told).reverse(), [lines])
  const shown = useMemo(() => rows.filter((r) => passes(r, picks)), [rows, picks])
  const runs = useMemo(() => folded(shown), [shown])
  const kinds = useMemo(() => repeats(shown), [shown])
  const flat = view === 'lines' ? runs.map((r) => r.row.id) : kinds.map((k) => k.like)

  const { before, older } = read
  useEffect(() => {
    if (view === 'repeats' && before === 'some' && lines.length < ENOUGH) older()
  }, [view, before, older, lines.length])

  const known = near === null || near === 'failed' ? null : near
  const total =
    known === null
      ? null
      : look.levels.length === 0
        ? Object.values(known.levels).reduce((a, l) => a + sum(l), 0)
        : look.levels.reduce((a, l) => a + sum(known.levels[l]), 0)
  const errors = known === null ? null : sum(known.levels.error)

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'l' || e.metaKey || e.ctrlKey || e.altKey || !(e.target instanceof Element))
        return
      if (e.target.closest('input,textarea,select,[role=dialog],[role=listbox]') !== null) return
      onLive(!live)
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [live, onLive])

  const bars = useMemo(
    () => (counts === null || counts === 'failed' ? [] : barsOf(counts)),
    [counts],
  )
  const marks = useMarks(bars, source)

  const step = (by: 1 | -1) => {
    const next = flat[flat.indexOf(open as never) + by]
    if (next !== undefined) setOpen(next)
  }
  const clear = () => {
    setPicks([])
    setText('')
    onLook({ levels: [], find: '', between: null })
  }
  const go = {
    picks,
    onPicks: (p: Pick1[]) => {
      setPicks(p)
      setOpen(null)
    },
    onLevels: (levels: LevelPick[]) => {
      onLook({ levels })
      setOpen(null)
    },
    onFind: (words: string) => {
      onLook({ find: words })
      setView('lines')
      setOpen(null)
    },
    onAround: (between: [number, number]) => {
      setPicks([])
      setText('')
      onLive(false)
      onLook({ find: '', levels: [], between })
      setView('lines')
      setOpen(null)
    },
  }
  return {
    text,
    setText,
    picks,
    setPicks,
    view,
    setView,
    open,
    setOpen,
    read,
    counts,
    near,
    known,
    lines,
    rows,
    shown,
    runs,
    kinds,
    total,
    errors,
    bars,
    marks,
    step,
    narrowed:
      picks.length > 0 || look.levels.length > 0 || look.find !== '' || look.between !== null,
    clear,
    go,
    row: typeof open === 'number' ? shown.find((r) => r.id === open) : undefined,
    kind: typeof open === 'string' ? kinds.find((k) => k.like === open) : undefined,
    longer: LOG_RANGES[LOG_RANGES.findIndex((r) => r.value === look.range) + 1],
  }
}
