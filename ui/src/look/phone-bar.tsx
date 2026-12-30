import { Link } from '@tanstack/react-router'
import type { Open } from '../components/shell/open'
import { cn } from '../lib/cn'
import { Icon } from './dots'
import { FIRST, type MenuId, useLine } from './menu'
import { useCounts } from './reads'

const PLACE =
  'relative grid min-h-11 cursor-pointer select-none content-start justify-items-center gap-[5px] border-0 bg-transparent p-0 text-[11px] text-muted-foreground leading-[14px] no-underline hover:no-underline [&>svg]:text-foreground'
const ON = 'font-medium text-foreground'

/** The foot of a phone: three places and Search, which holds the rest of the menu. */
export function PhoneBar({
  open,
  searching,
  onSearch,
}: {
  open: Open
  searching: boolean
  onSearch: (open: boolean) => void
}) {
  const at = useLine(open)
  const counts = useCounts()
  // What is reached from Search is marked there.
  const inside = searching || (at !== null && !FIRST.some((l) => l.id === at))
  const bad: Partial<Record<MenuId, string | undefined>> = {
    apps: counts.apps?.bad,
    computers: counts.computers?.bad,
  }
  return (
    <nav
      aria-label="Places"
      data-place="frame/bar#Phone"
      className={cn(
        'pointer-events-auto! fixed inset-x-0 bottom-0 hidden h-[calc(56px+max(26px,env(safe-area-inset-bottom)))] grid-cols-4 border-line border-t bg-background pt-[11px] max-rail:grid',
        // Over Search, whose room ends where this begins, and under every panel and question.
        searching ? 'z-[96]' : 'z-20',
      )}
    >
      {FIRST.map((l) => {
        const here = !inside && at === l.id
        return (
          <Link
            key={l.id}
            {...l.to}
            activeProps={{}}
            onClick={() => onSearch(false)}
            aria-current={here ? 'page' : undefined}
            aria-label={bad[l.id] === undefined ? undefined : `${l.label}, ${bad[l.id] ?? ''}`}
            className={cn(PLACE, here && ON)}
          >
            <Icon name={l.icon} />
            <span className={cn(bad[l.id] !== undefined && 'text-bad')}>{l.label}</span>
          </Link>
        )
      })}
      <button
        type="button"
        aria-expanded={searching}
        className={cn(PLACE, inside && ON)}
        onClick={() => onSearch(!searching)}
      >
        <Icon name="search" />
        Search
      </button>
    </nav>
  )
}
