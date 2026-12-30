import { Link, type NavigateOptions } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { Button } from '../components/ui/button'
import { cn } from '../lib/cn'

// A part of a page: its heading, a quiet way to all of it at the right, and its lines.

/** The way to the whole of something, right of a heading: small words, a large place to press. */
export const ALL =
  'relative flex-none cursor-pointer border-0 bg-transparent p-0 text-muted-foreground text-note no-underline after:absolute after:inset-x-0 after:top-1/2 after:h-11 after:min-w-11 after:-translate-y-1/2 hover:text-foreground hover:no-underline'

export function Part({
  title,
  aside,
  place,
  className,
  children,
}: {
  title: string
  /** `all`: where the whole of it is. Else a few quiet words. */
  aside?: ReactNode
  /** Its id on the design map. */
  place: string
  className?: string
  children: ReactNode
}) {
  return (
    <section data-place={place} className={cn('min-w-0', className)}>
      <div className="flex items-baseline justify-between gap-3">
        <h2 className="m-0 min-w-0 text-section">{title}</h2>
        {aside !== undefined && (
          <span className="flex flex-none gap-5 text-muted-foreground text-note">{aside}</span>
        )}
      </div>
      {children}
    </section>
  )
}

export const All = ({ to, children }: { to: NavigateOptions; children: ReactNode }) => (
  <Link {...to} activeProps={{}} className={ALL}>
    {children}
  </Link>
)

/** The lines under a heading, each with a thin line over it. */
export const LINES = 'm-0 mt-3 list-none p-0 [&>li]:border-line [&>li]:border-t'

/** A name that leads somewhere is underlined in gold under the pointer. */
export const LEADS =
  'text-foreground no-underline decoration-2 decoration-gold underline-offset-4 hover:no-underline'

/** One part could not be read; the rest of the page stands. */
export function Unread({ again, why }: { again: () => void; why?: string }) {
  return (
    <div className="mt-3 border-line border-t pt-4 text-ui">
      <p className="m-0">This could not be read.</p>
      <p className="m-0 mt-0.5 text-muted-foreground">{why ?? 'Everything else goes on.'}</p>
      <Button variant="outline" size="sm" className="mt-3" onClick={again}>
        Try again
      </Button>
    </div>
  )
}

/** What is still coming: open dots in its own shape. */
export const Open = ({
  w,
  h,
  className,
}: {
  w: number | string
  h: number
  className?: string
}) => (
  <span
    aria-hidden="true"
    className={cn('block max-w-full [background:var(--open)]', className)}
    style={{ width: w, height: h }}
  />
)
