import { Fragment, type ReactNode } from 'react'
import { DEVICE_ICON } from '../components/shell/open'
import type { Found } from '../components/shell/search-items'
import { cn } from '../lib/cn'
import type { ModuleManifest } from '../lib/modules/manifest'
import { placeOf } from '../lib/places'
import { AppPicture, Icon, type IconName } from './dots'
import { pictureOf } from './mark'
import { SETTINGS_LINE, second } from './menu'
import { type Count, useCounts } from './reads'

// One answer of Search in the new look: its picture, and the letters that were typed in it.

export const GROUP: Partial<Record<Found['group'], string>> = {
  Settings: 'Pages',
  Logs: 'In what it says',
}

const BY_ID: readonly [start: string, icon: IconName][] = [
  ['menu:settings', 'settings'],
  ['menu:updates', 'updates'],
  ['menu:waiting', 'waiting'],
  ['menu:alerts', 'alerts'],
  ['menu:activity', 'activity'],
  ['device:', 'computers'],
  ['log:', 'logs'],
  ['logs?', 'logs'],
  ['settings:', 'settings'],
  ['do:out', 'door'],
  ['do:add', 'grid'],
  ['do:fold', 'more'],
  ['do:', 'settings'],
  ['/problems', 'alerts'],
  ['/waiting', 'waiting'],
  ['/lately', 'activity'],
  ['/logs', 'logs'],

  ['/computers', 'computers'],
  ['/profile', 'key'],
  ['home/signin', 'key'],
  ['system/updates', 'updates'],
  ['network', 'net'],
  ['storage', 'files'],
  ['system', 'computers'],
]
/** A page nothing above names goes by the line it stands under in the map. */
const BY_ITEM: Record<string, IconName> = { health: 'activity', logs: 'logs', system: 'computers' }
const iconOf = (id: string): IconName =>
  id === '/'
    ? 'home'
    : (BY_ID.find(([start]) => id.startsWith(start))?.[1] ?? BY_ITEM[placeOf(id)[1].id] ?? 'grid')

export function FoundPicture({ item }: { item: Found }) {
  return (
    <span className="grid w-8 flex-none place-items-center text-foreground">
      {item.module !== undefined ? (
        <AppPicture id={pictureOf(item.module)} name={item.label} />
      ) : 'app' in item.icon && !item.id.startsWith('menu:') ? (
        <AppPicture id={item.icon.app} name={item.icon.app} whose="own" />
      ) : (
        <Icon name={item.icon === DEVICE_ICON.watchos ? 'watch' : iconOf(item.id)} />
      )}
    </span>
  )
}

/** What waits behind a line of the menu, at its right, as in the bar. */
export function FoundCount({ id }: { id: string }) {
  const counts: Record<string, Count> = useCounts()
  const count = counts[id.slice('menu:'.length)]
  if (count === undefined) return null
  return (
    <span
      className={cn(
        'ml-auto text-note',
        count.bad === undefined ? 'text-muted-foreground' : 'text-bad',
      )}
    >
      {count.bad ?? count.n}
    </span>
  )
}

/** The letters that were typed are heavier. */
export function Marked({ text, query }: { text: string; query: string }): ReactNode {
  const words = query.trim().split(/\s+/).filter(Boolean)
  if (words.length === 0) return text
  const any = new RegExp(
    `(${words.map((w) => w.replace(/[\\^$.*+?()[\]{}|]/g, '\\$&')).join('|')})`,
    'iu',
  )
  return text.split(any).map((part, i) =>
    i % 2 === 1 ? (
      // biome-ignore lint/suspicious/noArrayIndexKey: a part is known by where it stands.
      <b key={i} className="font-semibold">
        {part}
      </b>
    ) : (
      // biome-ignore lint/suspicious/noArrayIndexKey: a part is known by where it stands.
      <Fragment key={i}>{part}</Fragment>
    ),
  )
}

/** The rest of the menu, which a phone has only here. */
export const menuItems = (modules: readonly ModuleManifest[]): Found[] =>
  [...second(modules), SETTINGS_LINE].map((l) => ({
    id: `menu:${l.id}`,
    group: 'Pages',
    label: l.label,
    words: '',
    icon: { app: l.label },
    go: { to: l.to },
  }))
