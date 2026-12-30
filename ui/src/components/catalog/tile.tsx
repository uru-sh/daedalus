import { BoxIcon } from 'lucide-react'
import type { Says } from '../../lib/app-groups'
import { cn } from '../../lib/cn'
import { markOf } from '../../lib/marks'
import type { Shelf } from '../../lib/modules/catalog'
import { hasPicture } from '../../look/dots'
import { Mark, pictureOf } from '../../look/mark'
import { either } from '../../look/on'
import { State } from '../apps/tiles'
import { Face } from '../home/rows'
import { IconTile } from '../icon-tile'
import { TILE } from '../tokens'
import { nameOf } from './words'

/** What is several together goes by the first of them that has a picture. */
const idOfEntry = (s: Shelf) =>
  [s.id, ...s.entry.parts].find((id) => hasPicture(pictureOf(id))) ?? s.id

const LookFace = ({ s }: { s: Shelf; size: number }) => (
  <Mark id={idOfEntry(s)} name={nameOf(s)} size={32} />
)

function OldFace({ s, size }: { s: Shelf; size: number }) {
  const mark = markOf(s.id, s.entry.icon === null ? undefined : `/${s.entry.icon}`)
  if (mark === null) return <Face icon={BoxIcon} size={size} />
  return <IconTile src={mark} size={size} />
}

/** Its own mark, or a box. */
export const EntryFace = either(OldFace, LookFace)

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
        <EntryFace s={s} size={40} />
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
