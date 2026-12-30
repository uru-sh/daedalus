import { Link, type NavigateOptions } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { ExplainToggle } from '../../components/explain'
import { cn } from '../../lib/cn'
import type { IconName } from '../dots'
import { Small } from '../face'
import { LEADS, LINES, Open } from '../part'

// What the pages of the home computer are laid out with.

/** What is big at the left, the facts of it at the right. */
export const SIDES =
  'grid grid-cols-[minmax(0,1fr)_336px] gap-x-14 gap-y-10 max-[77.5rem]:grid-cols-[minmax(0,1fr)_288px] max-[77.5rem]:gap-x-10 max-[62.5rem]:grid-cols-1 max-rail:gap-y-[30px]'
export const LEFT = 'flex min-w-0 flex-col gap-10 max-rail:gap-[30px]'
export const RIGHT =
  'flex min-w-0 flex-col gap-9 max-[62.5rem]:grid max-[62.5rem]:grid-cols-2 max-[62.5rem]:gap-x-10 max-rail:flex! max-rail:gap-[30px]'
export const HALVES =
  'grid grid-cols-2 gap-x-14 gap-y-10 max-[62.5rem]:gap-x-10 max-rail:grid-cols-1 max-rail:gap-y-[30px]'
/** The one large figure of a part. */
export const BIG = 'font-light text-[32px] leading-9 tracking-[-0.03em]'

/** Dots under a word: what it means is a press away. */
export const Why = ({ children, says }: { children: string; says: ReactNode }) => (
  <span className="relative">
    {children}
    <ExplainToggle className="block" label={`What “${children}” means`} content={says} />
  </span>
)

export type Known = { k: ReactNode; v: ReactNode; id?: string; bad?: boolean }

/** Name left, value right. `null` is a value still coming. */
export const Knowns = ({ rows }: { rows: readonly Known[] }) => (
  <dl className="m-0 mt-3">
    {rows.map((r, i) => (
      <div
        key={r.id ?? (typeof r.k === 'string' ? r.k : String(i))}
        className="flex min-h-10 items-center justify-between gap-x-5 border-line border-t py-2 text-ui max-rail:min-h-[46px]"
      >
        <dt className="min-w-0 flex-none max-w-[65%] text-muted-foreground">{r.k}</dt>
        <dd
          className={cn(
            'm-0 min-w-0 text-balance text-right [overflow-wrap:anywhere]',
            r.bad === true && 'text-bad',
          )}
        >
          {r.v === null ? <Open w={72} h={12} /> : r.v}
        </dd>
      </div>
    ))}
  </dl>
)

export type Going = {
  id?: string
  to: NavigateOptions | null
  face: IconName | ReactNode
  name: string
  what: ReactNode
  value?: ReactNode
  bad?: boolean
}

/** A picture, two lines and a value; the whole of it leads somewhere. */
export function Goings({ rows, label }: { rows: readonly Going[]; label: string }) {
  return (
    <ul className={LINES} aria-label={label}>
      {rows.map((r) => {
        const inner = (
          <>
            {typeof r.face === 'string' ? <Small name={r.face as IconName} /> : r.face}
            <span className="min-w-0">
              <b className="block truncate font-medium text-ui">{r.name}</b>
              <span className="block text-muted-foreground [overflow-wrap:anywhere] rail:truncate">
                {r.what}
              </span>
            </span>
            <span
              className={cn('text-right', r.bad === true ? 'text-bad' : 'text-muted-foreground')}
            >
              {r.value}
            </span>
          </>
        )
        return (
          <li key={r.id ?? r.name}>
            {r.to === null ? (
              <div className={GOING}>{inner}</div>
            ) : (
              <Link
                {...r.to}
                activeProps={{}}
                className={cn(LEADS, GOING, 'hover:[&_b]:underline')}
              >
                {inner}
              </Link>
            )}
          </li>
        )
      })}
    </ul>
  )
}
const GOING =
  'grid min-h-[52px] grid-cols-[32px_minmax(0,1fr)_auto] items-center gap-x-3.5 py-1.5 text-note max-rail:min-h-[60px]'
