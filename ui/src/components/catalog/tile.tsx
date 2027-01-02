import type { Says } from '../../lib/app-groups'
import { cn } from '../../lib/cn'
import type { Shelf } from '../../lib/modules/catalog'
import { hasPicture } from '../../look/dots'
import { Mark, pictureOf } from '../../look/mark'
import { State } from '../apps/tiles'
import { TILE } from '../tokens'
import { nameOf } from './words'

/** What is several together goes by the first of them that has a picture. */
const idOfEntry = (s: Shelf) =>
  [s.id, ...s.entry.parts].find((id) => hasPicture(pictureOf(id))) ?? s.id

export const LookFace = ({ s }: { s: Shelf; size: number }) => (
  <Mark id={idOfEntry(s)} name={nameOf(s)} size={32} />
)

/** One thing to add, or that is here: its icon, its name, and what to know of it. */
export function EntryTile({
  s,
  line,
  says,
  onOpen,
}: {
  s: Shelf
  line: string
  says: Says | null
  onOpen: () => void
}) {
  return (
    <li className="min-w-0">
      <button
        type="button"
        data-entry={s.id}
        className={cn(TILE, 'cursor-pointer')}
        onClick={onOpen}
      >
        <LookFace s={s} size={40} />
        <span className="min-w-0 flex-1">
          <b className="block truncate font-semibold leading-5">{nameOf(s)}</b>
          {says !== null ? (
            <State says={says} />
          ) : (
            line !== '' && (
              <span className="block truncate text-muted-foreground text-ui">{line}</span>
            )
          )}
        </span>
      </button>
    </li>
  )
}
