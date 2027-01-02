import type { PlacedApp } from '../../host/controller/generated'
import type { DotState } from '../viz'

/** How an app on another computer stands, in one sentence, and what to know of it. */
export function says(p: PlacedApp): { dot: DotState; words: string; sub: string | null } {
  const on = p.computerName
  const why = p.why?.says ?? null
  const back = (what: string) => (p.reached ? null : `${what} when ${on} is back.`)
  if (p.gone)
    return {
      dot: 'warn',
      words: `${on} is no longer one of your computers`,
      sub: `What ${p.name} kept there is still on it.`,
    }
  switch (p.is) {
    case 'coming':
      if (!p.reached) return { dot: 'run', words: `Waits for ${on}`, sub: back('It starts') }
      // It was asked, and cannot do it yet: no internet there.
      if (why !== null)
        return {
          dot: 'run',
          words: `Waits to start on ${on}`,
          sub: `${why} It tries again by itself.`,
        }
      return {
        dot: 'run',
        words: p.next === null ? `Asking ${on}` : `Starting on ${on}`,
        sub: p.next,
      }
    case 'leaving':
      return {
        dot: 'run',
        words: p.deleting ? `Being deleted from ${on}` : `Being taken off ${on}`,
        sub: back('It goes') ?? why ?? p.next,
      }
    case 'runs':
      return {
        dot: p.reached ? 'ok' : 'off',
        words: `Runs on ${on}`,
        sub: p.reached ? p.next : `${on} is asleep or off now.`,
      }
    case 'off':
      return { dot: 'off', words: 'Off', sub: `Its data is still on ${on}.` }
    case 'stuck': {
      const left = p.data ? `Its data is still on ${on}.` : 'Nothing of it is there.'
      return {
        dot: 'bad',
        words: `It did not start on ${on}`,
        sub: why === null ? left : `${why} ${left}`,
      }
    }
  }
}

/** The same words where its computer is named beside them: "It did not start". */
export const saysThere = (p: PlacedApp): string => {
  const { words } = says(p)
  const on = [` on ${p.computerName}`, ` from ${p.computerName}`].find((w) => words.endsWith(w))
  return on === undefined ? words : words.slice(0, -on.length)
}

/** It can still change by itself. */
export const moving = (p: PlacedApp): boolean =>
  !p.gone && (p.is === 'coming' || p.is === 'leaving')

/** It did not start, and left nothing there: it can go to any computer. */
export const nowhere = (p: PlacedApp): boolean => !p.gone && p.is === 'stuck' && !p.data
