import type { ReactNode } from 'react'
import { cn } from '../lib/cn'

/**
 * The title block: what this page is, how it is in one line, and what can be
 * done to it, right of the first line. `sub` is a page inside a thing (its
 * Logs, its Health), one step smaller.
 */
export function PageHead({
  title,
  aside,
  mark,
  sub = false,
  place = false,
  everything = false,
  children,
}: {
  title: ReactNode
  /** The actions: one main button at most. */
  aside?: ReactNode
  /** A picture at the right of the whole head, beside the line too. */
  mark?: ReactNode
  sub?: boolean
  /** A place's first page: on a phone Search and the person stand beside its title. */
  place?: boolean
  /** The page ends in its Parts and logs (`id="everything"`): a way down to it, but on a phone. */
  everything?: boolean
  /** The line under the title. */
  children?: ReactNode
}) {
  // A long title takes a phone's whole width: its actions stand under the line.
  const long = typeof title === 'string' && title.length > 22
  return (
    <header
      className={cn('mb-[30px] grid grid-cols-[minmax(0,1fr)_auto] items-end gap-x-6', place && '')}
    >
      <h1
        data-page-title
        className={cn(
          'm-0 -ml-[0.05em] min-w-0 text-foreground [overflow-wrap:anywhere]',
          sub ? 'text-sub' : 'text-title',
          long && 'text-balance max-rail:col-span-full',
        )}
      >
        {title}
      </h1>
      {aside !== undefined && (
        <div className="row-span-2 flex flex-none items-center gap-2.5 self-end max-rail:order-last max-rail:col-span-full max-rail:row-span-1 max-rail:pt-[18px] empty:hidden">
          {aside}
        </div>
      )}
      {mark !== undefined && <div className="row-span-2 pt-0.5 max-rail:row-span-1">{mark}</div>}
      {(children !== undefined || everything) && (
        <div
          className={cn(
            mark === undefined
              ? 'col-start-1 max-rail:col-span-full'
              : 'col-start-1 max-rail:col-span-full',
            place && '',
            everything && 'min-h-[1lh]',
            'mt-2 flex min-w-0 max-w-[44rem] flex-wrap items-center gap-x-2 text-pretty text-state text-muted-foreground',
            '[&_span>span:empty:first-child]:mt-[calc((1lh-0.5rem)/2)] [&_span>span:empty:first-child]:self-start',
          )}
        >
          {children}
        </div>
      )}
    </header>
  )
}

/**
 * The way up, over the title: `‹ Apps › lintel`, each a link. Only what is above this page. A phone
 * has it in the title bar.
 */
export function Crumbs({ children }: { children: ReactNode }) {
  return (
    <nav
      aria-label="Above this page"
      className={
        '-mt-[18px] mb-[22px] flex h-[18px] items-center gap-1 text-muted-foreground text-note max-rail:hidden [&>a:hover]:text-foreground [&>a]:relative [&>a]:flex [&>a]:items-center [&>a]:gap-1 [&>a]:text-muted-foreground [&>a]:no-underline [&>a]:after:absolute [&>a]:after:-inset-x-1 [&>a]:after:-inset-y-3 [&_svg]:size-3.5 [&_svg]:flex-none'
      }
    >
      {children}
    </nav>
  )
}
