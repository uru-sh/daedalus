import type { NavigateOptions } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { cn } from '../lib/cn'
import { All, Part } from './part'

// What an app's pages are made of: parts, and in them a name at the left with its value at the right.

/** The wide parts at the left, what is short at the right; one under another where there is no room. */
export const SIDES =
  'grid grid-cols-1 gap-x-10 gap-y-10 @min-[44rem]/page:grid-cols-[minmax(0,1fr)_288px] @min-[62rem]/page:grid-cols-[minmax(0,1fr)_336px] @min-[62rem]/page:gap-x-14 @min-[62rem]/page:gap-y-11'
export const SIDE = 'flex min-w-0 flex-col gap-10 @min-[62rem]/page:gap-11'

/** A line with something at each end. */
export const FACT_ROW =
  'flex min-h-10 min-w-0 items-center justify-between gap-5 border-line border-t py-2 text-ui max-rail:min-h-[46px]'

export function Fact({
  k,
  title,
  children,
}: {
  k: ReactNode
  title?: string | undefined
  children: ReactNode
}) {
  return (
    <div className={FACT_ROW} title={title}>
      <span className="min-w-0 flex-none text-muted-foreground max-w-[60%]">{k}</span>
      <span className="min-w-0 text-right tabular-nums [overflow-wrap:anywhere]">{children}</span>
    </div>
  )
}

/** The lines of a part. */
export const Facts = ({ className, children }: { className?: string; children: ReactNode }) => (
  <div className={cn('@container/board mt-3', className)}>{children}</div>
)

/** A part of names and values, taking what components/service/detail.tsx takes. */
export function LookDetail({
  title,
  to,
  all,
  place,
  children,
}: {
  title: string
  to?: NavigateOptions
  all?: string
  place?: string
  children: ReactNode
}) {
  return (
    <Part
      title={title}
      place={place ?? ''}
      {...(to === undefined ? {} : { aside: <All to={to}>{all}</All> })}
    >
      <Facts>{children}</Facts>
    </Part>
  )
}
