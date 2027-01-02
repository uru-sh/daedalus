import type { Happened } from '../../host/controller/generated'
import { dayOf } from '../../lib/home'
import { NAMED } from '../menu'

// The words of Activity and Waiting that only the new look has: whole days, and what each tab holds.

/** "14 February", with the year once it is another one. */
export function dateOf(at: number, now: number): string {
  const d = new Date(at * 1000)
  const year = d.getFullYear() === new Date(now).getFullYear() ? {} : { year: 'numeric' as const }
  return d.toLocaleDateString('en-GB', { day: 'numeric', month: 'long', ...year })
}

/** A day as a heading: "Today", "Yesterday", "Sunday, 27 December". */
export function longDay(at: number, now: number): string {
  const near = dayOf(at, now)
  if (near === 'Today' || near === 'Yesterday') return near
  const week = new Date(at * 1000).toLocaleDateString('en-GB', { weekday: 'long' })
  return `${week}, ${dateOf(at, now)}`
}

/** How far off an end is: "in 19 days". */
export function left(at: number, now: number): string {
  const days = Math.ceil((at * 1000 - now) / 86_400_000)
  return days < 0
    ? 'ended'
    : days === 0
      ? 'today'
      : days === 1
        ? 'in 1 day'
        : `in ${String(days)} days`
}

export type Kept = 'all' | 'updates' | 'app' | 'computers' | 'settings'
export const KEPT: readonly { id: Kept; label: string }[] = [
  { id: 'all', label: 'All' },
  { id: 'updates', label: 'Updates' },
  { id: 'app', label: NAMED.apps },
  { id: 'computers', label: NAMED.computers },
  { id: 'settings', label: 'Settings' },
]
/** Which tab holds it, beside All: a restart of an app is the app's, one of all of it the computer's. */
export function keptBy(e: Happened): Kept {
  if (e.kind === 'update' || e.kind === 'settings')
    return e.kind === 'update' ? 'updates' : 'settings'
  if (e.kind === 'computer') return 'computers'
  if (e.kind === 'restart' && e.about.length === 0) return 'computers'
  return 'app'
}

const DAY = 86_400
export const DAYS = 30

/** How much of each happened on each of the last 30 days, today the last. A day before the oldest
 *  one read is null: nobody looked. */
export function eachDay(
  events: readonly Happened[],
  now: number,
  whole: boolean,
): (number | null)[] {
  const start = new Date(now)
  start.setHours(0, 0, 0, 0)
  const at = (e: Happened) => DAYS - 1 - Math.ceil((start.getTime() / 1000 - e.at) / DAY)
  const oldest = Math.min(...events.map(at))
  const days: (number | null)[] = Array.from({ length: DAYS }, (_, i) =>
    whole || i >= oldest ? 0 : null,
  )
  for (const e of events) {
    const i = at(e)
    if (i >= 0 && i < DAYS) days[i] = (days[i] ?? 0) + 1
  }
  return days
}
