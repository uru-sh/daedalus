import { nowhere } from '../components/placed/says'
import type { PlacedApp, Verdict } from '../host/controller/generated'
import { entriesOf } from '../lib/app-groups'
import { markOf, runs } from '../lib/marks'
import type { ModuleSwitch } from '../lib/module-switch'
import type { ModuleManifest } from '../lib/modules/manifest'
import { idOf, pictureOf } from './mark'

// Every app of the home, and which of them run: what the Apps page lists, and the one count of the
// menu, Home, Apps and a computer's page.

export type Listed = {
  key: string
  /** Whose picture and page it has. */
  kind: 'own' | 'service' | 'placed' | 'site'
  id: string
  name: string
  /** The id of its picture. */
  picture: string
  /** The computer it is on: null keeps the home, and a site is on none. */
  on: string | null | undefined
  is: 'runs' | 'down' | 'off'
}

/** What was written here, and what of it stands with somebody else. */
export type Own = {
  apps: readonly { name: string; stage: string; isNew: boolean }[]
  external: readonly { id: string; name: string }[]
}

export function everyApp(
  list: Own,
  switches: readonly ModuleSwitch[],
  modules: readonly ModuleManifest[],
  verdict: Verdict | null,
  placed: readonly PlacedApp[],
): Listed[] {
  const said = new Map(verdict?.services.map((s) => [`${s.owner.kind}/${s.owner.id}`, s]))
  const down = (key: string) => said.get(key)?.status === 'down'
  return [
    ...list.apps.map((a): Listed => {
      const key = `app/${a.name}`
      const off = a.stage === 'off' || a.isNew
      return {
        ...{ key, kind: 'own', id: a.name, name: a.name, picture: a.name, on: null },
        is: down(key) ? 'down' : off ? 'off' : 'runs',
      }
    }),
    ...list.external.map(
      (e): Listed => ({
        ...{
          key: `site ${e.id}`,
          kind: 'site',
          id: e.id,
          name: e.name,
          picture: '',
          on: undefined,
        },
        is: 'runs',
      }),
    ),
    ...entriesOf(modules, switches, verdict, []).map((s): Listed => {
      // Of a module with several, the one it is named by is said to be down.
      const its = s.runs === undefined || s.id === runs(s.module)
      return {
        ...{ key: s.id, kind: 'service', id: s.id, name: s.name, on: null },
        picture: pictureOf(idOf(markOf(s.id, s.logo) ?? s.id)),
        is: s.state?.says === 'Off' ? 'off' : its && down(`module/${s.module}`) ? 'down' : 'runs',
      }
    }),
    ...placed
      .filter((p) => !nowhere(p))
      .map(
        (p): Listed => ({
          key: `${p.app} on ${p.computer}`,
          ...{ kind: 'placed', id: p.app, name: p.name, picture: p.app, on: p.computer },
          is: p.is === 'runs' ? 'runs' : 'off',
        }),
      ),
  ]
}

/** How many run, and how many do not answer. One that is switched off is neither. */
export const tally = (apps: readonly Pick<Listed, 'is'>[]) => ({
  running: apps.filter((a) => a.is === 'runs').length,
  down: apps.filter((a) => a.is === 'down').length,
})
