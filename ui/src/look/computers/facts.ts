import { disksOf } from '../../components/device/view'
import type { StatusDocument, Telemetry } from '../../host/controller/generated'
import { called, newer, waitsForPress } from '../../lib/agent/updates'
import { duration } from '../../lib/format'
import { whenOf } from '../../lib/home'
import { osName } from '../../lib/os-name'
import type { NodeRow } from '../../lib/repo/nodes'
import { type ComputerKind, kindOf } from '../dots'

// What the Computers pages say of a computer, in the words of the new look.

/** What is known of the machine: its own report first, then its system and its name. */
export type Shape = { os: string; form?: string | null; model?: string | null; name: string }

export function kindFor({ os, form, model, name }: Shape): ComputerKind {
  if (form === 'laptop') return 'laptop'
  if (os !== 'macos') return kindOf(os)
  // Macs older than their first report are called after what they are.
  const says = `${model ?? ''} ${name}`
  if (/mac ?book/i.test(says)) return 'laptop'
  if (/mac ?mini/i.test(says)) return 'mini'
  return form == null ? 'laptop' : /imac|mac ?pro/i.test(says) ? 'pc' : 'mini'
}

const WHAT: Record<ComputerKind, string> = {
  laptop: 'Laptop',
  mini: 'Desktop',
  pc: 'Desktop',
  phone: 'Phone',
  server: 'Home computer',
  tablet: 'Tablet',
  watch: 'Watch',
}
/** "Laptop, macOS". */
export const whatIs = (shape: Shape): string =>
  shape.os === 'watchos' ? WHAT.watch : `${WHAT[kindFor(shape)]}, ${osName(shape.os)}`

/** "01:12", "yesterday", "28 Dec". */
export const at = (seconds: number, now: number): string => whenOf(seconds, now).replace(/^Y/, 'y')

export type How = {
  /** One word for a list: "Asleep". */
  word: string
  /** The same with its time: "Asleep since 01:12". */
  says: string
  on: boolean
  bad: boolean
}

type Seen = Pick<NodeRow, 'connected' | 'away' | 'lastSeenAt' | 'light'>

/** How a computer is. Asleep is no fault: only one that should answer and does not is. */
export function howIs(n: Seen, up: number | null, now: number): How {
  const seen = at(Date.parse(n.lastSeenAt) / 1000, now)
  const off = (word: string, since = true) => ({
    word,
    says: since ? `${word} since ${seen}` : word,
    on: false,
    bad: false,
  })
  if (n.connected === null) return off('Not known now', false)
  if (n.connected)
    return {
      word: n.light ? 'Open now' : 'On',
      says: n.light ? 'Open now' : up === null ? 'On' : `On for ${duration(up)}`,
      on: true,
      bad: false,
    }
  if (n.light) return { ...off('Closed'), says: `Last open ${seen}` }
  if (n.away === 'slept') return off('Asleep')
  if (n.away === 'no-answer') return { ...off('Does not answer'), bad: true }
  // It said that it goes, or nobody knows why.
  return off(n.away === 'left' || n.away === 'quiet' ? 'Off' : 'Away')
}

/** "3 are on. Den is asleep." */
export function headline(all: readonly { name: string; how: How }[]): string {
  const on = all.filter((c) => c.how.on)
  const rest = all.filter((c) => !c.how.on)
  const first =
    on.length === 0
      ? 'None is on.'
      : on.length === 1
        ? `${on[0]?.name ?? ''} is on.`
        : `${String(on.length)} are on.`
  if (rest.length > 2) {
    const silent = rest.filter((c) => c.how.bad).length
    const quiet = rest.length - silent
    return [
      first,
      quiet > 0 && `${String(quiet)} ${quiet === 1 ? 'is' : 'are'} asleep or off.`,
      silent > 0 && `${String(silent)} ${silent === 1 ? 'does' : 'do'} not answer.`,
    ]
      .filter(Boolean)
      .join(' ')
  }
  return [first, ...rest.map((c) => `${c.name} ${says(c.how)}.`)].join(' ')
}
const says = ({ word, bad }: How) =>
  bad
    ? 'does not answer'
    : word === 'Not known now'
      ? 'is not known now'
      : `is ${word.toLowerCase()}`

export type Room = { used: number; total: number }

export function roomOf(t: Telemetry | null): Room | null {
  const disks = t === null ? [] : disksOf(t)
  const total = disks.reduce((n, d) => n + (d.total_bytes ?? 0), 0)
  const free = disks.reduce((n, d) => n + (d.free_bytes ?? 0), 0)
  return total === 0 ? null : { used: total - free, total }
}

/** What is to be known of its version, when there is something. */
export function versionNote(s: StatusDocument): string | null {
  if (s.restart_pending) return 'Restarts on the new one'
  if (newer(s.update_ready, s.version))
    return `${called(s.update_ready ?? '', s)} ${waitsForPress(s) ? 'is ready' : 'comes soon'}`
  return waitsForPress(s) ? 'Updates when you ask' : null
}

/** Two minutes for each value, six hours in all: a shorter list is filled up with gaps, before it
 *  where the computer is on and so began late, after it where it stopped. */
const STEPS = 180
export const sixHours = (values: readonly number[], on: boolean): (number | null)[] => {
  const gap = Array.from({ length: Math.max(0, STEPS - values.length) }, () => null)
  return on ? [...gap, ...values.slice(-STEPS)] : [...values.slice(-STEPS), ...gap]
}

/** "Usually 8 to 30%. Highest 15:35, 62%.": between a tenth and nine tenths of the time. */
export function usually(
  values: readonly (number | null)[],
  now: number,
  /** Whether the last value is of now: else nobody knows when the highest was. */
  timed: boolean,
): string | null {
  const known = values.filter((v) => v !== null)
  if (known.length < 10) return null
  const sorted = [...known].sort((a, b) => a - b)
  const part = (p: number) => Math.round(sorted[Math.floor((sorted.length - 1) * p)] ?? 0)
  const [low, high] = [part(0.1), part(0.9)]
  const top = sorted.at(-1) ?? 0
  const back = (values.length - 1 - values.indexOf(top)) * 120
  const when = timed ? ` ${at(now / 1000 - back, now)}, ` : ' '
  return `Usually ${low === high ? String(low) : `${String(low)} to ${String(high)}`}%. Highest${when}${String(Math.round(top))}%.`
}
