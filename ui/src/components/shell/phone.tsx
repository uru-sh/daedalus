import { Link } from '@tanstack/react-router'
import { ChevronLeft } from 'lucide-react'
import { useEffect, useState } from 'react'
import type { Account } from '../../core/settings/types'
import { cn } from '../../lib/cn'
import type { ThemeChoice } from '../../lib/theme'
import { useLine } from '../../look/menu'
import type { Open } from './open'

// The frame on a phone: the four places at the bottom, and on top the way back with the page's name
// once its title has scrolled away. A place's own page has Search and the person beside its title.

export function PhoneTop({
  open,
}: {
  open: Open
  alone: boolean
  account: Promise<Account | null>
  theme: ThemeChoice
  onSearch: () => void
}) {
  const past = usePast(44)
  const line = useLine(open)
  // Alerts, Waiting and Activity are lines of the menu, not pages under Home, and
  // every part of Settings is chosen on its page.
  const up = open.place.id === 'home' || line === 'settings' ? undefined : open.up.at(-1)
  if (up === undefined)
    // Both are in Search, at the bottom.
    return null
  return (
    <div
      data-phone-bar=""
      className={cn(
        'sticky top-0 z-20 hidden grid-cols-[1fr_auto_1fr] items-center gap-2 px-2.5 pt-(--inset-top) max-rail:grid',
        'h-[calc(48px+var(--inset-top))] bg-background',
        past && 'shadow-[0_1px_0_var(--border)]',
      )}
    >
      <Link
        {...up.to}
        activeProps={{}}
        className={cn(
          'flex h-11 min-w-0 items-center gap-0.5 justify-self-start pr-2 text-state font-medium text-muted-foreground no-underline transition-colors duration-[120ms] hover:no-underline active:text-foreground',
          // The whole name while it stands alone, its own third once the title is beside it.
          past && 'max-w-full',
        )}
      >
        <ChevronLeft className="size-[22px] flex-none" />
        <span className="truncate">{up.label}</span>
      </Link>
      <b
        aria-hidden="true"
        className={cn(
          'max-w-[46vw] truncate text-state font-bold transition-[opacity,translate] duration-150',
          !past && 'translate-y-1 opacity-0',
        )}
      >
        {open.title}
      </b>
    </div>
  )
}

function usePast(px: number): boolean {
  const [past, setPast] = useState(false)
  useEffect(() => {
    const look = () => setPast(window.scrollY > px)
    look()
    window.addEventListener('scroll', look, { passive: true })
    return () => window.removeEventListener('scroll', look)
  }, [px])
  return past
}
