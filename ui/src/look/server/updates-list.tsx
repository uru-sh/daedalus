import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { Button } from '../../components/ui/button'
import { cn } from '../../lib/cn'
import type { Page } from '../../lib/places'
import { LEADS, LINES, Open } from '../part'
import type { News } from './updates-notes'

// One row of Updates: what it is, what is new in it, from which version to which, and its button.

const ROW =
  'grid min-h-[66px] grid-cols-[32px_minmax(0,1fr)_minmax(0,180px)_110px_86px] items-center gap-x-[18px] py-2 text-ui max-[77.5rem]:grid-cols-[32px_minmax(0,1fr)_minmax(0,170px)_86px] max-rail:grid-cols-[32px_minmax(0,1fr)_auto] max-rail:gap-x-3.5 max-rail:gap-y-[3px] max-rail:py-3.5'

/** `top`: right under the page's tabs, whose line is the first. */
export const UpdateLines = ({
  label,
  top = false,
  children,
}: {
  label: string
  top?: boolean
  children: ReactNode
}) => (
  <ul
    className={cn(LINES, 'border-line border-b', top && '-mt-5 [&>li:first-child]:border-t-0')}
    aria-label={label}
  >
    {children}
  </ul>
)

export function UpdateLine({
  face,
  name,
  news,
  from,
  to,
  on,
  onOpen,
  refused = null,
  children,
}: {
  face: ReactNode
  name: string
  news: News
  from?: string
  to?: string
  /** The computer it runs on. */
  on?: string
  onOpen?: () => void
  refused?: string | null
  /** Its button, or its tick. */
  children: ReactNode
}) {
  return (
    <li>
      <div className={ROW}>
        <span className="self-center max-rail:row-span-2 max-rail:self-start max-rail:pt-1">
          {face}
        </span>
        <span className="min-w-0 max-rail:col-start-2">
          {onOpen === undefined ? (
            <b className="block font-medium [overflow-wrap:anywhere]">{name}</b>
          ) : (
            <button
              type="button"
              onClick={onOpen}
              title={`What is new in ${name}`}
              className={cn(
                LEADS,
                'relative block cursor-pointer border-0 bg-transparent p-0 text-left font-medium [overflow-wrap:anywhere] after:absolute after:-inset-x-2 after:-inset-y-3 hover:underline',
              )}
            >
              {name}
            </button>
          )}
          {news.says === null ? (
            <Open w={220} h={10} className="my-[5px]" />
          ) : (
            <span className="line-clamp-1 text-muted-foreground [overflow-wrap:anywhere] max-rail:line-clamp-2">
              {news.read && <span className="text-foreground">Read first: </span>}
              {news.says}
            </span>
          )}
        </span>
        <span className="min-w-0 text-muted-foreground tabular-nums max-rail:col-start-2 max-rail:row-start-2">
          <span className="[overflow-wrap:anywhere]">
            {from !== undefined && from !== to && (
              <>
                {from} <span className="sr-only">to</span>
                <span aria-hidden="true">→</span>{' '}
              </>
            )}
            <span className="text-foreground">{to}</span>
          </span>
          {on !== undefined && (
            <span className="rail:hidden">{to === undefined ? on : `, ${on}`}</span>
          )}
        </span>
        <span className="truncate text-muted-foreground max-[77.5rem]:hidden">{on}</span>
        <span className="justify-self-end max-rail:col-start-3 max-rail:row-span-2 max-rail:row-start-1">
          {children}
        </span>
      </div>
      {refused !== null && (
        <p role="alert" className="m-0 pb-3 pl-[50px] text-bad text-ui">
          {refused}
        </p>
      )}
    </li>
  )
}

const WIDE = 'min-w-[74px]'
export const RowButton = ({
  says,
  of,
  busy = false,
  onPress,
}: {
  says: string
  of: string
  busy?: boolean
  onPress: () => void
}) => (
  <Button
    type="button"
    variant="outline"
    size="sm"
    className={WIDE}
    aria-label={`${says} ${of}`}
    disabled={busy}
    onClick={onPress}
  >
    {says}
  </Button>
)
export const RowLink = ({ page, of }: { page: Page; of: string }) => (
  <Button asChild variant="outline" size="sm" className={WIDE}>
    <Link {...page.to} activeProps={{}} aria-label={`Open ${of}`}>
      Open
    </Link>
  </Button>
)

/** Whether it goes with the others: in the place of its button while several are chosen. */
export const RowTick = ({
  on,
  of,
  busy,
  onPress,
}: {
  on: boolean
  of: string
  busy: boolean
  onPress: () => void
}) => (
  <Button
    type="button"
    variant="outline"
    size="sm"
    className={cn(WIDE, on && 'bg-foreground! text-background!')}
    aria-pressed={on}
    aria-label={`${on ? 'Chosen' : 'Choose'}: ${of}`}
    disabled={busy}
    onClick={onPress}
  >
    {on ? 'Chosen' : 'Choose'}
  </Button>
)
