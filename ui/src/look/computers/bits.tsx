import type { ReactNode } from 'react'
import { type LineRow, Lines } from '../../components/device/kit'
import { cn } from '../../lib/cn'
import { LINES, Open } from '../part'

/** Something said across the page, between two lines: what waits, or from when the page is. Right
 *  under the row of parts that row's line is its first. */
export const NOTE =
  'mb-7 flex flex-wrap items-center justify-between gap-x-6 gap-y-3 border-line border-y py-3.5 text-body [[data-tabs]+&]:border-t-0 [[data-tabs]+&]:pt-0'

/** A form or a question in the page: between two lines, not on a box. After another, that one's last
 *  line is enough. */
export const BETWEEN =
  'border-line border-y py-5 [[data-tabs]+&]:border-t-0 [[data-tabs]+&]:pt-0 [.border-y+&]:border-t-0 [.border-y+&]:pt-0'

/** Lines made of rows that open something, the first with its line as well. */
export const ROWS = cn(LINES, '[&>li]:border-t!')

/** Facts under a heading, the first with a line over it as the others. */
export const Facts = ({ rows }: { rows: LineRow[] }) => (
  <div className="mt-3 border-line border-t">
    <Lines rows={rows} />
  </div>
)

/** Three of them before they are read. */
export const FactsComing = () => (
  <div className="mt-3 border-line border-t">
    {[0, 1, 2].map((i) => (
      <div
        key={i}
        className="flex h-10 items-center justify-between border-line border-b last:border-b-0"
      >
        <Open w={104} h={12} />
        <Open w={64} h={12} />
      </div>
    ))}
  </div>
)

/** Nothing under a heading, in a quiet line. */
export const Quietly = ({ children }: { children: ReactNode }) => (
  <p className="m-0 mt-3 border-line border-t pt-3 text-muted-foreground text-ui">{children}</p>
)
