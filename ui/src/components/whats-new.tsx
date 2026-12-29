import type { Notes } from '../host/controller/generated'
import { cn } from '../lib/cn'
import { num } from '../lib/format'
import { OutIcon } from './out-icon'

/** "4 of 41 changes", where not all of them are here. */
export const countOf = ({ new: some, of }: Notes): string | null =>
  some.length === 0 || some.length >= of ? null : `${num(some.length)} of ${num(of)} changes`

/** The page with all of it. What a publisher wrote is only ever opened as a page. */
export const pageOf = (n: Notes): string | null => (n.all.startsWith('https://') ? n.all : null)

/**
 * What is new in a version, of Daedalus or of an app: what to know before the update first and
 * whole, then the first few changes in the words of who made it.
 */
export function WhatsNew({
  notes,
  title,
  className,
}: {
  notes: Notes
  /** Over what is new, where nothing beside it says of which version. */
  title?: string
  className?: string
}) {
  const count = countOf(notes)
  const page = pageOf(notes)
  if (notes.before.length === 0 && notes.new.length === 0 && page === null) return null
  return (
    <div className={cn('flex max-w-[56ch] flex-col gap-2 text-ui', className)}>
      {notes.before.length > 0 && (
        <>
          <p className="m-0 font-semibold">Before you update</p>
          <Few of={notes.before} />
        </>
      )}
      {notes.new.length > 0 && (
        <>
          {(title !== undefined || notes.before.length > 0) && (
            <p className="m-0 font-semibold">{title ?? 'New'}</p>
          )}
          <Few of={notes.new} className="text-muted-foreground" />
        </>
      )}
      <p className="m-0 flex flex-wrap gap-x-3 text-muted-foreground">
        {count !== null && <span>{count}</span>}
        {page !== null && (
          <a href={page} target="_blank" rel="noreferrer">
            All notes <OutIcon />
          </a>
        )}
      </p>
    </div>
  )
}

const Few = ({ of, className }: { of: string[]; className?: string }) => (
  <ul className={cn('m-0 flex list-disc flex-col gap-1 pl-4 [overflow-wrap:anywhere]', className)}>
    {of.map((line) => (
      <li key={line}>{line}</li>
    ))}
  </ul>
)
