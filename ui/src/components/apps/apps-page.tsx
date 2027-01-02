import { Link } from '@tanstack/react-router'
import { useRef } from 'react'
import { type GroupId, groupsOf } from '../../lib/app-groups'
import { cn } from '../../lib/cn'
import { useEdges } from '../edges'
import { useModules } from '../tab-status'

const CHIP =
  'inline-flex h-8 flex-none items-center rounded-full bg-raised px-3.5 font-semibold text-foreground text-ui no-underline transition-colors duration-[120ms] hover:bg-lifted hover:no-underline active:bg-press max-rail:h-10'

/** All, or one group: an address each. On a phone they scroll. */
export function Chips({ group }: { group: GroupId | null }) {
  const modules = useModules()
  const all = [{ id: null, label: 'All' }, ...groupsOf(modules)]
  const nav = useRef<HTMLElement>(null)
  const edges = useEdges(nav, `[data-tab="${group ?? 'apps'}"]`)
  return (
    <nav
      ref={nav}
      onScroll={edges.onScroll}
      aria-label="Which apps"
      className={cn(
        'relative -mx-1 flex min-w-0 gap-1.5 overflow-x-auto px-1 py-0.5 [scrollbar-width:none] max-rail:-mx-5 max-rail:px-5 [&::-webkit-scrollbar]:hidden',
        edges.className,
      )}
    >
      {all.map((g) => (
        <Link
          key={g.label}
          to="/apps"
          // The chosen one pressed again is All again.
          search={g.id === null || g.id === group ? {} : { tab: g.id }}
          replace
          activeProps={{}}
          data-tab={g.id ?? 'apps'}
          aria-current={g.id === group ? 'page' : undefined}
          className={cn(
            CHIP,
            g.id === group && 'bg-primary text-primary-foreground hover:bg-primary',
          )}
        >
          {g.label}
        </Link>
      ))}
    </nav>
  )
}
