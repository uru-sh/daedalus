import { expect, it } from 'vitest'
import type { PlacedApp, Verdict } from '../host/controller/generated'
import { runs } from '../lib/marks'
import type { ModuleSwitch } from '../lib/module-switch'
import type { ModuleManifest } from '../lib/modules/manifest'
import { servicesOf } from '../lib/places'
import { everyApp, tally } from './running'

const MODULES = Object.values(
  import.meta.glob<ModuleManifest>('../modules/*/manifest.ts', { eager: true, import: 'manifest' }),
)

const own = (name: string, more = {}) => ({ name, stage: 'live', isNew: false, ...more })
const list = {
  apps: [own('ledger'), own('diary', { stage: 'off' }), own('recipes', { isNew: true })],
  external: [{ id: 'shop', name: 'Shop' }],
}
const down = (kind: string, id: string) => ({ owner: { kind, id, name: id }, status: 'down' })
const at = (now: string) =>
  ({ app: 'notes', name: 'Notes', computer: 'den', now }) as unknown as PlacedApp

it('counts what runs once, wherever it stands and whether or not it has an address', () => {
  const none = MODULES.flatMap((m) => m.tabs.flatMap((t) => [t.nix ?? []].flat()))
  const off = none.map((id) => ({ id, running: false, web: [] }) as unknown as ModuleSwitch)
  const count = (placed: PlacedApp[] = [], verdict: Verdict | null = null, of = list) =>
    tally(everyApp(of, off, MODULES, verdict, placed))
  // What a home always has: a page whose module has no switch.
  const always = count([], null, { apps: [], external: [] }).running
  expect(count().running - always).toBe(2)
  expect(count([at('runs')]).running - always).toBe(3)
  expect(count([at('waiting')]).running - always).toBe(2)
  const said = { services: [down('app', 'ledger')] } as unknown as Verdict
  expect(count([], said)).toEqual({ running: always + 1, down: 1 })
})

it('says of a module with several that one is down: the one it is named by', () => {
  const named = servicesOf(MODULES).find((s) => s.runs !== undefined && s.id === runs(s.module))
  const said = { services: [down('module', named?.module ?? '')] } as unknown as Verdict
  expect(everyApp(list, [], MODULES, said, []).filter((a) => a.is === 'down')).toHaveLength(1)
})
