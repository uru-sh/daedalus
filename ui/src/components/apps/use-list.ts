import { useMemo, useState } from 'react'
import { entriesOf, type GroupId, groupsOf, type Says, stateOf } from '../../lib/app-groups'
import type { AppListData, AppListRow } from '../../lib/apps/replies'
import type { ExternalApp } from '../../lib/external-apps'
import type { ModuleSwitch } from '../../lib/module-switch'
import { usePlaying, useVerdict, useWaiting } from '../home/reads'
import { useModules } from '../tab-status'

// What the Apps page lists, whichever way it is drawn: its groups, what is looked for, and what each
// says of itself.

export type View = 'grid' | 'list'
export type { AppListData }

const KEEP = 'daedalus:apps'

export function useView(): [View, (v: View) => void] {
  const [view, set] = useState<View>(() => {
    try {
      return localStorage.getItem(KEEP) === 'list' ? 'list' : 'grid'
    } catch {
      return 'grid'
    }
  })
  return [
    view,
    (v) => {
      set(v)
      try {
        localStorage.setItem(KEEP, v)
      } catch {
        // It is only not remembered.
      }
    },
  ]
}

export type Only = 'all' | 'wrong' | 'setup' | 'waits' | 'live' | 'lab' | 'off'
const ONLY: readonly (readonly [Only, string])[] = [
  ['all', 'All'],
  ['wrong', 'Need a look'],
  ['setup', 'Setting up'],
  ['waits', 'Change waits'],
  ['live', 'Open to anyone'],
  ['lab', 'At home only'],
  ['off', 'Closed'],
]

/** Changed here, and not applied yet. */
const waits = (a: AppListRow) => !a.managedInNix && !a.isNew && a.drift.length > 0

const capital = (s: string): string => s.charAt(0).toUpperCase() + s.slice(1)

export const siteSays = (e: ExternalApp): Says =>
  e.state === 'failed'
    ? { dot: 'bad', says: 'Not published' }
    : e.state === 'building'
      ? { dot: 'run', says: 'Building' }
      : e.warnings.length > 0
        ? { dot: 'warn', says: capital(e.warnings[0] ?? '') }
        : { dot: null, says: 'Site' }

export function useList({
  group,
  list,
  switches,
}: {
  group: GroupId | null
  list: AppListData
  switches: ModuleSwitch[]
}) {
  const modules = useModules()
  const verdict = useVerdict().value
  const waiting = useWaiting().value
  const playing = usePlaying().value
  const [q, setQ] = useState('')
  const [show, setShow] = useState<Only>('all')
  const newer = useMemo(
    () => waiting?.things.flatMap((t) => (t.kind === 'updates' ? t.names : [])) ?? [],
    [waiting],
  )
  const services = useMemo(
    () => entriesOf(modules, switches, verdict, newer),
    [modules, switches, verdict, newer],
  )
  const asked = q.trim().toLowerCase()
  const met = (...words: (string | null | undefined)[]) =>
    asked === '' || words.join(' ').toLowerCase().includes(asked)

  const said = (a: AppListRow): Says | null => {
    if (a.isNew) return { dot: 'run', says: 'Setting up' }
    const is =
      stateOf(verdict?.services.find((v) => v.owner.kind === 'app' && v.owner.id === a.name)) ??
      (a.stage === 'off' ? { dot: null, says: 'Closed' } : null)
    if (!waits(a)) return is
    return is === null
      ? { dot: null, says: 'Change waits' }
      : { ...is, says: `${is.says}, change waits` }
  }
  const wrong = (dot: Says['dot'] | undefined) => dot === 'bad' || dot === 'warn'
  const ownIs: Record<Only, (a: AppListRow) => boolean> = {
    all: () => true,
    wrong: (a) => wrong(said(a)?.dot),
    setup: (a) => a.isNew,
    waits,
    live: (a) => a.stage === 'live',
    lab: (a) => a.stage === 'lab',
    off: (a) => a.stage === 'off',
  }
  // A site kept elsewhere is open to anyone.
  const siteIs = (e: ExternalApp, o: Only) =>
    o === 'all' || o === 'live' || (o === 'wrong' && wrong(siteSays(e).dot))
  const only: { value: Only; label: string }[] = ONLY.flatMap(([value, label]) => {
    const n =
      list.apps.filter(ownIs[value]).length + list.external.filter((e) => siteIs(e, value)).length
    return n === 0 && value !== show
      ? []
      : [{ value, label: value === 'all' ? label : `${label}, ${String(n)}` }]
  })
  const own = list.apps.filter((a) => met(a.name, a.description, a.hostname) && ownIs[show](a))
  const sites = list.external.filter(
    (e) => met(e.name, e.host, e.description, e.repo) && siteIs(e, show),
  )
  const found = services.filter((e) => met(e.name, e.line, e.words, e.id))
  const groups = groupsOf(modules).filter((g) => group === null || g.id === group)
  /** What a service says when nothing is wrong: what plays in it now, or what it is. */
  const line = (e: (typeof services)[number]) => {
    const now = playing?.now.find((s) => s.owner?.kind === 'module' && s.owner.id === e.module)
    return now !== undefined && (e.runs === undefined || e.id === 'jellyfin') ? now.name : e.line
  }
  return {
    ...{ modules, services, q, setQ, asked, met, show, setShow, only },
    ...{ own, sites, found, groups, said, line },
  }
}
