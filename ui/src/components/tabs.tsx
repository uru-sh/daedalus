import { Link, type LinkProps } from '@tanstack/react-router'
import { type ReactNode, useRef } from 'react'
import { cn } from '../lib/cn'
import { useEdges } from './edges'

// The row of pages inside one item. Navigation is always `replace`: stepping through tabs does not
// fill the history with every one visited on the way.

type TabItem<Id extends string = string> = {
  id: Id
  label: ReactNode
  /** Its state dot, before the label. */
  extra?: ReactNode
  /** Drawn dimmer: it is offered, but its subject is switched off. */
  muted?: boolean
}

/** A pill of the row, and its chosen look. The pages of one item and a list's groups share it. */
export const TAB =
  'relative -mb-px inline-flex flex-none cursor-pointer items-center gap-2 whitespace-nowrap border-transparent border-b-2 pb-[9px] text-ui font-normal text-muted-foreground no-underline transition-colors duration-[120ms] hover:text-foreground hover:no-underline max-rail:after:absolute max-rail:after:inset-x-0 max-rail:after:-top-3 max-rail:after:bottom-0'
export const TAB_ON = 'border-foreground font-medium text-foreground'
/** The row the tabs of a page or of a list stand in. */
export const TAB_ROW =
  'relative flex min-w-0 flex-1 gap-[22px] overflow-x-auto pt-3 -mt-3 shadow-[inset_0_-1px_0_var(--line)] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden max-rail:gap-5 max-rail:-mr-5 max-rail:pr-5'

export function TabBar<Id extends string>({
  tabs,
  active,
  linkTo,
  trailing,
  under = false,
}: {
  tabs: readonly TabItem<Id>[]
  active: string
  /** Where each tab goes: every caller keeps its own typed route, params and search. */
  linkTo: (id: Id) => LinkProps
  /** A control at the row's far end. */
  trailing?: ReactNode
  /** The row of what is open stands right above: these are plain words. */
  under?: boolean
}) {
  const nav = useRef<HTMLElement>(null)
  const edges = useEdges(nav, `[data-tab="${active}"]`)
  const plain = under
  return (
    <div
      data-tabs=""
      className={cn('mb-7 flex items-center gap-3 max-rail:mb-5', plain && '-mt-3 max-rail:-mt-2')}
    >
      <nav
        ref={nav}
        onScroll={edges.onScroll}
        className={cn(TAB_ROW, plain && 'mt-0 gap-5 pt-0 shadow-none', edges.className)}
      >
        {tabs.map((t) => (
          <Link
            key={t.id}
            {...linkTo(t.id)}
            data-tab={t.id}
            className={cn(
              TAB,
              t.id === active && TAB_ON,
              plain && 'mb-0 border-b-0 py-1 text-note max-rail:py-2 max-rail:text-ui',
            )}
            aria-current={t.id === active ? 'page' : undefined}
            // `active` is the only source of which tab is on: Link's own match would keep a default
            // tab lit beside the chosen one.
            activeProps={{}}
            replace
          >
            {t.extra}
            {t.label}
          </Link>
        ))}
      </nav>
      {trailing !== undefined && <span className="ml-auto flex-none">{trailing}</span>}
    </div>
  )
}
