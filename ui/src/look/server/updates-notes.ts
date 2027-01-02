import { useEffect, useMemo, useState } from 'react'
import { type Notes, notesKept, readNotes } from '../../components/updates/read-notes'
import { ceremonyFor } from '../../lib/image-ceremony'
import { breaksOf, type Pin, readGap } from '../../lib/updates'

// The one line an update is told in, from its own notes.

/** How many are read at once: each is a question to GitHub. */
const AT_ONCE = 3

/** Reads the notes of each that is ready, a few at a time, and says when one has come. */
export function useNewsOf(pins: readonly Pin[]): { settled: ReadonlySet<string> } {
  const ids = pins.filter((p) => p.row.hasNotes).map((p) => p.row.container)
  const key = ids.join(' ')
  const [settled, set] = useState<ReadonlySet<string>>(new Set())
  useEffect(() => {
    let on = true
    const left = key.split(' ').filter((id) => id !== '')
    const next = async (): Promise<void> => {
      const id = left.shift()
      if (id === undefined || !on) return
      if (notesKept(id) === undefined) await readNotes(id).catch(() => undefined)
      if (on) set((was) => new Set([...was, id]))
      return next()
    }
    for (let i = 0; i < AT_ONCE; i++) void next()
    return () => {
      on = false
    }
  }, [key])
  return useMemo(() => ({ settled }), [settled])
}

export type News = {
  /** Something in it is to be read before the button. */
  read: boolean
  /** `null` while its notes are still coming. */
  says: string | null
}

const sentence = (s: string) => {
  const t = s.trim().replace(/[.:;,]+$/, '')
  return `${t.charAt(0).toUpperCase()}${t.slice(1)}.`
}
const lower = (s: string) => {
  const t = s.trim().replace(/[.:;,]+$/, '')
  // A name or a code keeps its capitals.
  return /^[A-Z][a-z]* /.test(t) && !/^[A-Z][a-z]+ [A-Z]/.test(t)
    ? t.charAt(0).toLowerCase() + t.slice(1)
    : t
}

/** What can break as the notes of the versions up to its target say it. */
export const breaksIn = (p: Pin, notes: Notes | undefined, to = p.row.target): string[] =>
  notes?.gap == null
    ? []
    : breaksOf(readGap(notes.gap, to === p.row.tag ? null : to).ahead).map((b) => b.says)

export function newsOf(p: Pin, settled: ReadonlySet<string>): News {
  const notes = notesKept(p.row.container)
  const takes = ceremonyFor({ ...p.row, tag: p.row.tag ?? '' }, p.row.target)
  if (takes !== null) return { read: true, says: `${lower(takes)}.` }
  const breaks = breaksIn(p, notes)[0]
  if (breaks !== undefined) return { read: true, says: `${lower(breaks)}.` }
  if (p.careful) return { read: true, says: `a big step, from ${p.from} to ${p.to}.` }
  const quiet = { read: false }
  if (p.row.hasNotes && notes === undefined && !settled.has(p.row.container))
    return { ...quiet, says: null }
  const items =
    notes?.gap == null
      ? (notes?.build?.behind.map((c) => c.subject).reverse() ?? [])
      : readGap(notes.gap, p.row.target === p.row.tag ? null : p.row.target).ahead.flatMap((r) =>
          r.sections.flatMap((s) => s.items),
        )
  const [one] = items
  if (one !== undefined) return { ...quiet, says: sentence(one) }
  return {
    ...quiet,
    says:
      p.row.lockstep.length > 0
        ? `Moves together with ${p.row.lockstep.join(' and ')}.`
        : p.of !== null
          ? `Part of ${p.of}.`
          : 'Nothing was written about it.',
  }
}
