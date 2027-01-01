import type { ReactNode } from 'react'
import { cn } from '../../lib/cn'

// The lines Settings is made of, in the sizes of the drawing.

/** An option: its name and a quiet sentence, and its control in a column of its own. */
export const OPTION =
  'flex items-center gap-x-8 gap-y-3 border-line border-t py-4 max-[77.5rem]:gap-x-6 max-rail:has-[[data-slot=button]]:flex-col max-rail:has-[[data-slot=button]]:items-stretch'
/** The column of a field, as wide on every page. */
export const CONTROL =
  'w-[300px] flex-none max-[77.5rem]:w-[290px] max-rail:w-full [&_[data-slot=field]]:w-full'

/** A list with pictures: a line over each and one under the last. */
export const LIST = 'm-0 list-none border-line border-b p-0'
export const ROW =
  'relative flex min-h-[60px] items-center gap-[18px] border-line border-t py-2 text-ui max-rail:min-h-16 max-rail:gap-3.5'
/** The name of a row that opens: the whole row can be pressed, and says so in gold. */
export const OPENS =
  'cursor-pointer border-0 bg-transparent p-0 text-left font-medium text-foreground text-ui decoration-2 decoration-gold underline-offset-4 after:absolute after:inset-0 hover:underline focus-visible:outline-none focus-visible:after:outline-2 focus-visible:after:outline-foreground aria-expanded:underline'
/** Over the press of the whole row. */
export const OVER = 'relative z-[1]'

/** One of a list: a picture, a name over a quiet sentence, and at the right how it is or what to do. */
export function Line({
  face,
  name,
  says,
  end,
  place,
  below = false,
}: {
  face?: ReactNode
  name: ReactNode
  says?: ReactNode
  end?: ReactNode
  place?: string | undefined
  /** On a phone the right part goes under the words: it holds a button, or more than a word. */
  below?: boolean
}) {
  return (
    <li
      data-place={place}
      className={cn(ROW, below && 'max-rail:flex-wrap max-rail:gap-y-0 max-rail:py-3.5')}
    >
      {face}
      <span className="min-w-0 flex-1">
        <span className="block font-medium [overflow-wrap:anywhere]">{name}</span>
        {says !== undefined && (
          <span className="block text-pretty text-muted-foreground [overflow-wrap:anywhere]">
            {says}
          </span>
        )}
      </span>
      {end !== undefined && end !== null && (
        <span
          className={cn(
            'flex flex-none items-center justify-end gap-3.5 text-muted-foreground',
            below &&
              'max-rail:w-full max-rail:flex-wrap max-rail:justify-start max-rail:pt-3 max-rail:pb-0.5',
            below && face !== undefined && 'max-rail:pl-[46px]',
          )}
        >
          {end}
        </span>
      )}
    </li>
  )
}

/** Names and values, a line over each. */
export function Values({
  rows,
  className,
}: {
  rows: { k: string; v: ReactNode }[]
  className?: string
}) {
  return (
    <dl className={cn('m-0', className)}>
      {rows.map((r) => (
        <div
          key={r.k}
          className="flex min-h-10 items-center justify-between gap-5 border-line border-t py-2 text-ui max-rail:min-h-[46px]"
        >
          <dt className="max-w-[60%] flex-none text-muted-foreground">{r.k}</dt>
          <dd className="m-0 min-w-0 text-right tabular-nums [overflow-wrap:anywhere]">{r.v}</dd>
        </div>
      ))}
    </dl>
  )
}
