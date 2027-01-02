import type { AppLibrary, AppsDisk } from '../../host/controller/generated'
import { cn } from '../../lib/cn'
import { bytes } from '../../lib/format'
import { type LineRow, Lines } from '../device/kit'
import { diskName, placeOf, SHORT } from './words'

/** Worth a place of its own: there is a choice of disks, files on one, or one is nearly full. */
export const hasRoom = (
  disks: readonly AppsDisk[] | null,
  libraries: readonly AppLibrary[],
): boolean =>
  disks !== null && (disks.length > 1 || libraries.length > 0 || disks.some((d) => d.says !== null))

const list = (names: string[]): string =>
  names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names.at(-1) ?? ''}`

/** Each disk the apps of a computer can have: what is left on it, and whose files are there. One
 * that is away has a line as well. */
export function AppsRoom({
  disks,
  libraries,
  on,
}: {
  disks: readonly AppsDisk[]
  libraries: readonly AppLibrary[]
  on?: string
}) {
  const names = (of: readonly AppLibrary[]) => list([...new Set(of.map((l) => l.name))])
  const away = libraries.filter((l) => l.away)
  const rows: LineRow[] = [
    ...disks.map((d): LineRow => {
      const its = libraries.filter((l) => l.disk === d.id && !l.away)
      const said = [
        // The number stands beside it.
        d.why ?? SHORT[d.room],
        its.length === 0 ? null : `The files of ${names(its)} are here.`,
      ].filter((x): x is string => x !== null)
      return {
        id: d.id ?? 'own',
        k: diskName(d, on),
        v: (
          <span
            className={cn(
              d.room === 'low' && 'text-foreground',
              d.room === 'last' && 'text-danger-ink',
            )}
          >
            {`${bytes(d.free)} left of ${bytes(d.size)}`}
          </span>
        ),
        ...(said.length === 0 ? {} : { sub: said.join(' ') }),
      }
    }),
    ...away.map(
      (l): LineRow => ({
        id: `away-${l.app}-${l.folder}`,
        k: `The disk with the files of ${l.name}`,
        v: <span className="text-danger-ink">Not connected</span>,
        sub: `They are ${placeOf(l, on)}. Nothing was deleted.${l.left ? '' : ` ${l.name} starts by itself once it is connected.`}`,
      }),
    ),
  ]
  return <Lines rows={rows} />
}
