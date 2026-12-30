import type { ReactNode } from 'react'
import { cn } from '../../lib/cn'
import { bayer, Drawn } from '../graph'

// What the pages of what happened, what waits and what is wrong are built from, and the logs and a
// service after them: two columns, a name with its value, and a page with nothing on it.

/** What is read at the left; what is good to know beside it at the right, under it on a phone. */
export const Two = ({
  children,
  beside,
  className,
}: {
  children: ReactNode
  beside: ReactNode
  className?: string
}) => (
  <div
    className={cn(
      'grid grid-cols-[minmax(0,1fr)_336px] items-start gap-x-14 gap-y-11 max-[77.5rem]:grid-cols-[minmax(0,1fr)_288px] max-[77.5rem]:gap-x-10 max-[56rem]:grid-cols-1',
      className,
    )}
  >
    <div className="grid min-w-0 gap-y-[34px] [&>*]:min-w-0">{children}</div>
    <div className="grid min-w-0 gap-y-9 max-[56rem]:grid-cols-2 max-[56rem]:gap-x-10 max-rail:grid-cols-1 [&>*]:min-w-0">
      {beside}
    </div>
  </div>
)

/** A name and what it is, a line for each. */
export function Lines({ children, label }: { children: ReactNode; label: string }) {
  return (
    <ul aria-label={label} className="m-0 mt-3 list-none p-0 text-ui">
      {children}
    </ul>
  )
}
export const Line = ({
  name,
  children,
  bad = false,
}: {
  name: ReactNode
  children: ReactNode
  bad?: boolean
}) => (
  <li className="flex min-h-10 items-center justify-between gap-x-3 border-line border-t py-1.5 max-rail:min-h-[46px]">
    <span className="max-w-[62%] flex-none text-muted-foreground [overflow-wrap:anywhere]">
      {name}
    </span>
    <span
      className={cn('min-w-0 text-right [overflow-wrap:anywhere]', bad && 'font-medium text-bad')}
    >
      {children}
    </span>
  </li>
)
/** The last line of a list, when it is words. */
export const Words = ({ children }: { children: ReactNode }) => (
  <li className="border-line border-t py-[11px] text-muted-foreground text-note">{children}</li>
)

/** The rows of a page: a picture, a name with a line under it, and what stands at the end. */
export const ROWS =
  'm-0 mt-3 list-none border-line border-b p-0 text-ui [&>li]:border-line [&>li]:border-t'
export const ROW =
  'grid min-h-[60px] grid-cols-[32px_minmax(0,1fr)_auto] items-center gap-x-[18px] py-2 max-rail:min-h-16 max-rail:gap-x-3.5'

/** A page that has nothing to show: what will be here, and the one thing to do. */
export const Nothing = ({
  title,
  children,
  act,
}: {
  title: string
  children: ReactNode
  act?: ReactNode
}) => (
  <div className="max-w-[460px] pt-14 pb-16 max-rail:pt-7 max-rail:pb-10">
    <h2 className="m-0 font-medium text-[20px] leading-[26px]">{title}</h2>
    <p className="m-0 mt-2 text-muted-foreground text-ui">{children}</p>
    {act !== undefined && <div className="mt-[22px]">{act}</div>}
  </div>
)

/** One column for each, the oldest first: gold with a top of ink. Null was not looked at. */
export function Columns({
  values,
  rows = 30,
  label,
}: {
  values: readonly (number | null)[]
  rows?: number
  label: string
}) {
  const most = Math.max(1, ...values.map((v) => v ?? 0))
  return (
    <Drawn
      rows={rows}
      label={label}
      draw={(pen, w) => {
        const step = Math.max(3, Math.floor(w / values.length))
        const wide = step - 2
        values.forEach((v, i) => {
          const x0 = Math.round((i * (w - wide)) / Math.max(1, values.length - 1))
          if (v === null) {
            pen('muted', x0, rows - 3)
            return
          }
          if (v === 0) return
          const high = Math.max(2, Math.round((v / most) * (rows - 3)))
          for (let k = 0; k < high - 1; k++)
            for (let x = 0; x < wide; x++)
              if (bayer(x + i * step, rows - 2 - k) < 0.95 - ((high - 1 - k) / rows) * 0.8)
                pen('gold', x0 + x, rows - 2 - k)
          pen('ink', x0, rows - 1 - high, wide)
        })
        pen('ink', 0, rows - 1, w)
      }}
    />
  )
}

/** The words under a figure, spread from edge to edge. */
export const Axis = ({ at }: { at: readonly string[] }) => (
  <p className="m-0 mt-1.5 flex justify-between text-axis text-muted-foreground">
    {at.map((t, i) => (
      // biome-ignore lint/suspicious/noArrayIndexKey: two hours may read the same.
      <span key={i}>{t}</span>
    ))}
  </p>
)
