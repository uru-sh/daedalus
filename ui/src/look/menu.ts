import type { NavigateOptions } from '@tanstack/react-router'
import { useRouterState } from '@tanstack/react-router'
import type { Open } from '../components/shell/open'
import type { ModuleManifest } from '../lib/modules/manifest'
import { allPages, PLACES, type Place, type PlaceId, SETTINGS } from '../lib/places'
import type { IconName } from './dots'

// The menu: what the bar holds from top to foot. A phone has the first three and Search at the bottom,
// and the rest inside Search.

type Main = Exclude<PlaceId, 'here'>
export type MenuId = Main | 'updates' | 'waiting' | 'alerts' | 'activity'

type Line = { id: MenuId; label: string; icon: IconName; to: NavigateOptions }

const PICTURE: Record<Main, IconName> = {
  home: 'home',
  apps: 'grid',
  computers: 'computers',
  settings: 'settings',
}
const lineFor = ({ id, label }: Place): Line => ({
  id: id as Main,
  label,
  icon: PICTURE[id as Main],
  to: { to: id === 'home' ? '/' : `/${id}`, search: {} } as NavigateOptions,
})

export const FIRST: readonly Line[] = PLACES.map(lineFor)
export const SETTINGS_LINE: Line = lineFor(SETTINGS)
/** Where each of the first lines leads. */
export const TO = Object.fromEntries(FIRST.map((l) => [l.id, l.to])) as Record<
  Main,
  NavigateOptions
>
/** What the map calls a place. */
export const NAMED = Object.fromEntries(FIRST.map((l) => [l.id, l.label])) as Record<Main, string>

/** Updates is a page a module brings: where it is not, the line is not. */
export function second(modules: readonly ModuleManifest[]): Line[] {
  const updates = allPages(modules).find((p) => p.key === 'system/updates')
  return [
    ...(updates === undefined
      ? []
      : [{ id: 'updates', label: 'Updates', icon: 'updates', to: updates.to } as const]),
    { id: 'waiting', label: 'Waiting', icon: 'waiting', to: { to: '/waiting' } },
    { id: 'alerts', label: 'Alerts', icon: 'alerts', to: { to: '/problems' } },
    { id: 'activity', label: 'Activity', icon: 'activity', to: { to: '/lately' } },
  ]
}

const OWN: Record<string, MenuId> = {
  '/problems': 'alerts',
  '/waiting': 'waiting',
  '/lately': 'activity',
}

/** The line the open page belongs to. */
export function lineOf(open: Open, path: string): MenuId | null {
  if (open.lost === true) return null
  const own = OWN[path]
  if (own !== undefined) return own
  // Two of its parts are pages of a computer on the map, and stand under Settings all the same.
  if (path === '/settings') return 'settings'
  if (open.updates === true) return 'updates'
  return open.place.id === 'here' ? 'computers' : open.place.id
}

export const useLine = (open: Open): MenuId | null =>
  lineOf(open, useRouterState({ select: (s) => s.location.pathname }))
