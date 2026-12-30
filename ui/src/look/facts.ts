import type { ComputerVerdict, Concern } from '../host/controller/generated'
import type { Tile } from '../lib/home-tiles'
import type { NodeRow } from '../lib/repo/nodes'

// What the frame and Home say of the controller's answers, in the words of the new look.

/** A computer of the home: one window in the picture, one row in the lists. */
export type Computer = {
  /** Null is the one that keeps the home. */
  id: string | null
  name: string
  os: string
  on: boolean
  /** Why its window is dark. */
  says: 'On' | 'Asleep' | 'Off' | 'No answer'
}

/** The one that keeps the home first, then the others as the Computers list has them. A phone, a
 *  tablet or a watch is no computer here: it has no window. */
export function computersOf(
  home: string,
  answers: boolean,
  told: readonly ComputerVerdict[],
  nodes: readonly NodeRow[],
): Computer[] {
  const node = new Map(nodes.map((n) => [n.id, n]))
  return [
    { id: null, name: home, os: 'linux', on: answers, says: answers ? 'On' : 'No answer' },
    ...told
      .filter((c) => node.get(c.id)?.light !== true)
      .map((c): Computer => {
        const says =
          c.status === 'down'
            ? 'No answer'
            : c.status === 'off'
              ? 'Off'
              : c.status === 'fine' && c.since !== null
                ? 'Asleep'
                : 'On'
        return {
          id: c.id,
          name: c.name,
          os: node.get(c.id)?.os ?? '',
          on: says === 'On',
          says,
        }
      }),
  ]
}

/** How many apps run, and how many do not answer. One that is switched off is neither. */
export const tally = (tiles: readonly Tile[]) => ({
  running: tiles.filter((t) => t.href !== null && !t.down).length,
  down: tiles.filter((t) => t.down).length,
})

/** What is wrong as one sentence that names what it is about. */
export function fault({ name, says }: Pick<Concern, 'name' | 'says'>): string {
  const first = /^.*?[.!?](?=\s|$)/.exec(says)?.[0] ?? `${says}.`
  if (first.toLowerCase().includes(name.toLowerCase())) return first
  if (/^It /.test(first)) return `${name}${first.slice(2)}`
  if (/^(Does|Is|Has|Keeps|Stopped|Failed|Stops|Cannot)\b/.test(first))
    return `${name} ${first.charAt(0).toLowerCase()}${first.slice(1)}`
  return `${name}: ${first}`
}

/** "1 update is ready." */
export const many = (n: number, one: string, more: string): string =>
  `${String(n)} ${n === 1 ? one : more}`
