import { useMemo } from 'react'
import { fetchList } from '../components/every-app'
import { useActivity, useVerdict, useWaiting } from '../components/home/reads'
import { live } from '../components/live'
import { opensAt } from '../components/own-home/words'
import { useModules } from '../components/tab-status'
import type { ComputerVerdict, Verdict } from '../host/controller/generated'
import { useLink } from '../lib/client/link'
import { homeComputer } from '../lib/home-computer'
import { type Tile, tilesOf } from '../lib/home-tiles'
import type { ModuleManifest } from '../lib/modules/manifest'
import { fetchMachineNodesFn } from '../server/machines'
import { fetchPlacedAppsFn } from '../server/placing'
import { computersOf } from './facts'
import type { MenuId } from './menu'
import { everyApp, tally } from './running'

// What the menu and Home read together: each asked once for both.

const useList = live(fetchList, 60_000)
const useNodes = live(fetchMachineNodesFn, 60_000)
const usePlaced = live(fetchPlacedAppsFn, 60_000)

export { useActivity, useList, useNodes, useVerdict, useWaiting }

/** `tilesOf` asks for each as an app, and the verdict has the home's own under `module`: a service
 *  that is down is never marked on the old Home. With that page this goes into `tilesOf` (16.10). */
const silent = (verdict: Verdict | null, { owner }: Tile): boolean =>
  verdict?.services.some(
    (s) => s.status === 'down' && s.owner.kind === owner.kind && s.owner.id === owner.id,
  ) === true

/** Every app of the home and which run, null before the first answer: the one count there is. */
export function useApps(modules: readonly ModuleManifest[]) {
  const { value: read } = useList()
  const { value: verdict } = useVerdict()
  const { value: placed, failed } = usePlaced()
  return useMemo(
    () =>
      read === null || (placed === null && !failed)
        ? null
        : everyApp(read[0], read[1], modules, verdict, placed ?? []),
    [read, verdict, placed, failed, modules],
  )
}

/** Every app with an address, in the order of the map; null before the first answer. */
export function useTiles(modules: readonly ModuleManifest[]) {
  const { value: read, failed } = useList()
  const { value: verdict } = useVerdict()
  const tiles = useMemo(
    () =>
      read === null
        ? null
        : tilesOf(read[0].apps, read[1], verdict, modules, (address) =>
            opensAt(address, true, globalThis.location),
          ).map((t) => ({ ...t, down: t.down || silent(verdict, t) })),
    [read, verdict, modules],
  )
  return { tiles, failed }
}

const NONE: readonly ComputerVerdict[] = []

/** The computers of the home, null before both answers that name them. */
export function useComputers() {
  const { at } = useLink()
  const { value: verdict, failed } = useVerdict()
  const { value: nodes, failed: unnamed } = useNodes()
  const known = verdict !== null && (nodes !== null || unnamed)
  const computers = useMemo(
    () =>
      known
        ? computersOf(homeComputer(), at !== 'away', verdict?.computers ?? NONE, nodes ?? [])
        : null,
    [known, at, verdict, nodes],
  )
  return { computers, failed: failed && computers === null }
}

export type Count = { n: number; bad?: string } | undefined

/** The number at the right of each line of the menu; none before it was read, and none for nothing. */
export function useCounts(): Record<Exclude<MenuId, 'home' | 'activity' | 'settings'>, Count> {
  const modules = useModules()
  const listed = useApps(modules)
  const { computers } = useComputers()
  const { value: verdict } = useVerdict()
  const { value: waiting } = useWaiting()
  const some = (n: number): Count => (n === 0 ? undefined : { n })
  const apps = listed === null ? null : tally(listed)
  const silent = (computers ?? []).filter((c) => c.says === 'No answer').length
  const concerns = verdict?.home.concerns.length ?? 0
  const things = waiting?.things ?? []
  const updates = things.filter((t) => t.kind === 'updates')
  return {
    apps:
      apps === null
        ? undefined
        : apps.down > 0
          ? { n: apps.down, bad: `${String(apps.down)} down` }
          : some(apps.running),
    computers:
      computers === null
        ? undefined
        : silent > 0
          ? { n: silent, bad: `${String(silent)} silent` }
          : some(computers.length),
    updates: some(updates.reduce((n, t) => n + (t.count ?? 1), 0)),
    waiting: some(things.length),
    alerts: concerns === 0 ? undefined : { n: concerns, bad: String(concerns) },
  }
}
