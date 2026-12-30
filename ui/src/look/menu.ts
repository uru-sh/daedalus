import type { NavigateOptions } from '@tanstack/react-router'
import { useRouterState } from '@tanstack/react-router'
import type { Open } from '../components/shell/open'
import type { ModuleManifest } from '../lib/modules/manifest'
import { allPages, HERE } from '../lib/places'
import type { IconName } from './dots'

// The menu: what the bar holds from top to foot. A phone has the first three and Search at the bottom,
// and the rest inside Search.

export type MenuId =
  | 'home'
  | 'apps'
  | 'computers'
  | 'updates'
  | 'waiting'
  | 'alerts'
  | 'activity'
  | 'settings'

type Line = { id: MenuId; label: string; icon: IconName; to: NavigateOptions }

export const FIRST: readonly Line[] = [
  { id: 'home', label: 'Home', icon: 'home', to: { to: '/' } },
  { id: 'apps', label: 'Apps', icon: 'apps', to: { to: '/apps', search: {} } as NavigateOptions },
  { id: 'computers', label: 'Computers', icon: 'computers', to: { to: '/computers' } },
]

export const SETTINGS_LINE: Line = {
  id: 'settings',
  label: 'Settings',
  icon: 'settings',
  to: { to: '/settings', search: {} } as NavigateOptions,
}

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
  if (open.thing?.name === HERE.label && open.thing.rows.find((r) => r.on)?.id === 'updates')
    return 'updates'
  return open.place.id === 'here' ? 'computers' : open.place.id
}

export const useLine = (open: Open): MenuId | null =>
  lineOf(open, useRouterState({ select: (s) => s.location.pathname }))
