import { Link, type NavigateOptions } from '@tanstack/react-router'
import { ChevronRight } from 'lucide-react'
import type { ReactNode } from 'react'
import { cn } from '../../lib/cn'
import { Level as Dots } from '../../look/graph'
import { either, LOOK } from '../../look/on'
import { LEADS } from '../../look/part'
import { Progress } from '../viz'

// How full a few things are, one a row. The rows share their columns, so every bar is as long as the next.

export const LevelList = ({ children }: { children: ReactNode }) => (
  <ul
    data-levels=""
    className="m-0 list-none p-0 rail:grid rail:grid-cols-[auto_minmax(60px,1fr)_auto] rail:gap-x-4"
  >
    {children}
  </ul>
)

const ROW =
  'grid min-h-12 items-center gap-x-4 py-2 max-rail:grid-cols-[minmax(0,1fr)_auto] max-rail:gap-y-1.5 rail:col-span-full rail:grid-cols-subgrid'

export function Level({
  name,
  value,
  share,
  low = false,
  to,
}: {
  name: string
  value: ReactNode
  share: number | null
  /** The bar in the colour of what needs a look, as its device's own dot. */
  low?: boolean
  to?: NavigateOptions
}) {
  const inside = (
    <>
      <b
        className={cn(
          'min-w-0 truncate text-body font-semibold rail:max-w-[11rem]',
          LOOK && 'font-normal text-muted-foreground',
        )}
      >
        {name}
      </b>
      {LOOK ? (
        <span className="min-w-0 max-rail:order-4 max-rail:col-span-full">
          {share !== null && <Dots full={share / 100} />}
        </span>
      ) : (
        <Progress
          pct={share}
          tone={low ? 'warn' : undefined}
          className="max-rail:order-4 max-rail:col-span-full"
        />
      )}
      <span
        className={cn(
          'flex items-center justify-end gap-3 text-body tabular-nums',
          LOOK ? (low ? 'text-bad' : 'text-foreground') : 'text-muted-foreground',
        )}
      >
        {value}
        {to !== undefined && !LOOK && <ChevronRight className="size-4 flex-none text-faint" />}
      </span>
    </>
  )
  return (
    <li className="border-border border-t first:border-t-0 rail:col-span-full rail:grid rail:grid-cols-subgrid">
      {to === undefined ? (
        <div className={ROW}>{inside}</div>
      ) : (
        <Link
          {...to}
          className={cn(
            ROW,
            either(
              '-mx-3 rounded-lg px-3 text-foreground no-underline hover:bg-raised hover:no-underline',
              `${LEADS} hover:[&>b]:underline`,
            ),
          )}
        >
          {inside}
        </Link>
      )}
    </li>
  )
}
