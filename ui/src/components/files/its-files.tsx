import type { AppLibrary } from '../../host/controller/generated'
import { cn } from '../../lib/cn'
import type { LineRow } from '../device/kit'
import { asSentence, placeOf, roomOf, SHORT, waitsFor } from './words'

// Where the files of one app are, and how much more goes there: a line in the app's own words, or
// a row among the facts of its computer.

const TONE = { ok: '', low: 'text-foreground', bad: 'text-danger-ink' } as const

const several = (all: readonly AppLibrary[], l: AppLibrary): string =>
  all.length > 1 ? `Its files, ${l.folder}` : 'Its files'

/** Under an app: "Its files are in /mnt/films, with 1.2 TB left." */
export function ItsFiles({
  libraries,
  on,
}: {
  libraries: readonly AppLibrary[]
  /** The computer's name, where it is not this one. */
  on?: string
}) {
  return libraries.map((l) => {
    const { words, tone } = roomOf(l)
    const where = placeOf(l, on)
    return (
      <p
        key={l.folder}
        data-its-files={l.folder}
        className={cn('m-0 mt-1 text-muted-foreground text-ui wrap-anywhere', TONE[tone])}
      >
        {l.away
          ? `${several(libraries, l)} are ${where}, and that disk is not connected. ${waitsFor(l)}`
          : l.says === null
            ? `${several(libraries, l)} are ${where}, with ${words}.`
            : `${asSentence(l.says)} ${several(libraries, l)} are ${where}.`}
      </p>
    )
  })
}

/** The same as facts. */
export const filesRows = (libraries: readonly AppLibrary[], on?: string): LineRow[] =>
  libraries.map((l) => {
    const { words, tone } = roomOf(l)
    const where = asSentence(placeOf(l, on))
    const more = l.away ? waitsFor(l) : SHORT[l.room]
    return {
      id: `files-${l.folder}`,
      k: several(libraries, l),
      v: <span className={TONE[tone]}>{words}</span>,
      sub: more === null ? where : `${where} ${more}`,
    }
  })
