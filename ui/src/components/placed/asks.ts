import type { Is, OthersStay, PlaceAsks, Question } from '../../host/controller/generated'
import type { ModuleSwitch } from '../../lib/module-switch'
import { sizeOf } from '../own-home/words'

/** By the question's ID: what a person said, before it is sent. */
export type Said = Record<string, boolean>

export const isYes = (q: Question, said: Said): boolean => said[q.id] ?? q.yes

/** A yes that is not possible here cannot be given. One that stands can be taken back, and given
 * again before that is sent. */
export const isShut = (q: Question, said: Said): boolean =>
  q.why !== null && !q.yes && !isYes(q, said)

/** What the button that runs an app asks. One that is on its way or runs has its questions apart,
 * with a button of their own: this one shows none and says nothing of them, so what was said last
 * stays. */
export const asksWith = (is: Is, all: readonly Question[]): readonly Question[] =>
  is === 'off' || is === 'stuck' ? all : []

/** Every answer, also those nobody touched: what was shown is what is done. */
export const answersOf = (all: readonly Question[], said: Said): Said =>
  Object.fromEntries(all.map((q) => [q.id, isYes(q, said)]))

export const isChanged = (all: readonly Question[], said: Said): boolean =>
  all.some((q) => isYes(q, said) !== q.yes)

/** Whether the app needs this entered, with these answers. */
export const isNeeded = (a: PlaceAsks, answers: Said): boolean =>
  a.required && (a.questions.length === 0 || a.questions.some((id) => answers[id] === true))

/** Something the app needs with these answers was not typed, and its computer has it not. */
export const isMissing = (
  asks: readonly PlaceAsks[],
  answers: Said,
  typed: Record<string, string>,
  kept: readonly string[] = [],
): boolean =>
  asks.some(
    (a) => isNeeded(a, answers) && !kept.includes(a.id) && (typed[a.id] ?? '').trim() === '',
  )

type Asking = { id: string; questions: readonly Question[] }

/** The apps that these switches turn on and that ask something, each with its questions. */
export const askingOf = (
  changes: Record<string, boolean>,
  switches: readonly ModuleSwitch[],
): Asking[] =>
  switches
    .filter((s) => changes[s.id] === true)
    .map((s) => ({ id: s.id, questions: s.questions ?? [] }))
    .filter((a) => a.questions.length > 0)

/** What one asks that was switched on and waits for Apply. Later it is in its settings. */
export const asksNow = (m: ModuleSwitch): readonly Question[] =>
  m.desired && !m.running ? (m.questions ?? []) : []

/** What another answer does to an app that runs. `newer`: there is another version of it, and it is
 * sent whole. */
export const againOf = (newer: boolean): string =>
  `It starts again${newer ? ', in the other version' : ''}. What it keeps stays, also when you turn something off.`

/** What a yes costs. */
export function hintOf(q: Question): string | undefined {
  const costs = [
    ...(q.memory > 0 ? [`up to ${sizeOf(q.memory)} more memory`] : []),
    ...(q.download > 0 ? [`${sizeOf(q.download)} more to download`] : []),
  ]
  return costs.length === 0 ? undefined : `It takes ${costs.join(' and ')}.`
}

/** Whether the other apps of its computer are away for a minute or more when the app starts with
 * these answers: a Mac starts them again to give them more memory, or less. */
export function othersWait(
  stay: OthersStay | null | undefined,
  memory: number,
  all: readonly Question[],
  said: Said,
): boolean {
  if (!stay) return false
  const mb = takes({ memory, download: 0 }, all, said).memory
  return mb < stay.from || (stay.to !== null && mb > stay.to)
}

/** What the app takes with these answers, in MB. */
export function takes(
  app: { memory: number; download: number },
  all: readonly Question[],
  said: Said,
): { memory: number; download: number } {
  const yes = all.filter((q) => isYes(q, said))
  return {
    memory: yes.reduce((sum, q) => sum + q.memory, app.memory),
    download: yes.reduce((sum, q) => sum + q.download, app.download),
  }
}
