import type { Question } from '../../host/controller/generated'
import { sizeOf } from '../own-home/words'

/** By the question's ID: what a person said, before it is sent. */
export type Said = Record<string, boolean>

export const isYes = (q: Question, said: Said): boolean => said[q.id] ?? q.yes

/** A yes that is not possible here cannot be given. One given before can be taken back. */
export const isShut = (q: Question, said: Said): boolean => q.why !== null && !isYes(q, said)

/** Every answer, also those nobody touched: what was shown is what is done. */
export const answersOf = (all: readonly Question[], said: Said): Said =>
  Object.fromEntries(all.map((q) => [q.id, isYes(q, said)]))

export const isChanged = (all: readonly Question[], said: Said): boolean =>
  all.some((q) => isYes(q, said) !== q.yes)

/** What a yes costs. */
export function hintOf(q: Question): string | undefined {
  const costs = [
    ...(q.memory > 0 ? [`up to ${sizeOf(q.memory)} more memory`] : []),
    ...(q.download > 0 ? [`${sizeOf(q.download)} more to download`] : []),
  ]
  return costs.length === 0 ? undefined : `It takes ${costs.join(' and ')}.`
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
