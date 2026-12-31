import { Link, type NavigateOptions, useNavigate } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { PageHead } from '../../components/page'
import { PartsPage, STATE, StateSlot } from '../../components/parts'
import { useModules } from '../../components/tab-status'
import { TabBar } from '../../components/tabs'
import { Together } from '../../components/together'
import { Picker } from '../../components/ui/picker'
import { cn } from '../../lib/cn'
import { pagesOf, placeOf } from '../../lib/places'
import type { SettingsTab } from '../../lib/settings-tabs'
import { SETTINGS_LINE } from '../menu'

// Every page of Settings under one head: its parts stand in a menu beside what the open one holds, and
// on a phone in a field above it.

type PartId = SettingsTab | 'you'
type Item = { id: PartId; label: string; line: string; to: NavigateOptions }

const part = (id: SettingsTab, label: string, line: string): Item => ({
  id,
  label,
  line,
  to: { to: '/settings', search: id === 'general' ? {} : { tab: id } },
})

const ITEMS: readonly Item[] = [
  part('general', 'General', 'Saved as you change them. Read by every computer.'),
  { id: 'you', label: 'You', line: 'How your home knows you.', to: { to: '/profile' } },
  part('people', 'People', 'Who may come in, and what each may do.'),
  part('accounts', 'Accounts', 'What your home signs in to, and when each one ends.'),
  part('appearance', 'Look', 'Light or dark, for every page.'),
  part('network', 'Network', 'Addresses, and who gets in.'),
  part('infrastructure', 'Who does what', 'One program for each job.'),
  part('repository', 'Files', 'Your settings are files. They are kept with their history.'),
  part('developer', 'For developers', 'For people who write programs.'),
]

const ITEM =
  'relative block py-2 text-ui no-underline hover:text-foreground hover:no-underline before:absolute before:-inset-x-2 before:inset-y-0'

/** What the open part holds. A heading stands 12 px over its first line, and a list ends in a line. */
const BODY = cn(
  'flex min-w-0 flex-col gap-10 pb-16',
  '[&_section>header+div]:pt-1 [&_section>header:has(>.basis-full)+div]:pt-3',
  '[&_ul]:border-line [&_ul]:border-b',
  '[&_section>header:has(>div_[data-slot=button])]:pb-2',
)

/** Its parts read for themselves, so they come together. */
const APART: readonly PartId[] = ['you', 'network', 'infrastructure']

/** `page`: the key of the one that is open, where a part has more than one. */
export function SettingsFrame({
  open,
  page = `settings:${open}`,
  children,
}: {
  open: PartId
  page?: string
  children: ReactNode
}) {
  const go = useNavigate()
  const modules = useModules()
  const pages = open === 'people' ? pagesOf(placeOf(page)[1], modules) : []
  const here = ITEMS.find((i) => i.id === open) ?? (ITEMS[0] as Item)
  return (
    // What a part says of itself (how many can be reached) stands in the head's line.
    <PartsPage key={open}>
      <PageHead title={SETTINGS_LINE.label} place>
        <span className={STATE}>{here.line}</span>
        <StateSlot />
      </PageHead>
      <div className="hidden pb-6 max-rail:block">
        <Picker
          aria-label="Part of Settings"
          className="w-full font-medium"
          value={open}
          options={ITEMS.map((i) => ({ value: i.id, label: i.label }))}
          onChange={(id) => void go(ITEMS.find((i) => i.id === id)?.to ?? here.to)}
        />
      </div>
      <div className="grid grid-cols-[168px_minmax(0,1fr)] gap-12 max-[77.5rem]:grid-cols-[132px_minmax(0,1fr)] max-[77.5rem]:gap-7 max-rail:block">
        <nav aria-label="Settings" className="max-rail:hidden">
          {ITEMS.map((i) => (
            <Link
              key={i.id}
              {...i.to}
              activeProps={{}}
              aria-current={i === here ? 'page' : undefined}
              className={cn(
                ITEM,
                i === here ? 'font-medium text-foreground' : 'text-muted-foreground',
              )}
            >
              {i.label}
            </Link>
          ))}
        </nav>
        <div className={BODY}>
          {pages.length > 1 && (
            <div className="-mb-10 pt-3">
              <TabBar
                tabs={pages.map((p) => ({ id: p.key, label: p.label }))}
                active={page}
                under
                linkTo={(key) => pages.find((p) => p.key === key)?.to ?? { to: '/settings' }}
              />
            </div>
          )}
          {APART.includes(open) ? <Together>{children}</Together> : children}
        </div>
      </div>
    </PartsPage>
  )
}
