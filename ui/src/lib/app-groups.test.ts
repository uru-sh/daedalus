import { describe, expect, it } from 'vitest'
import type { Verdict } from '../host/controller/generated'
import { entriesOf, GROUPS, groupsOf } from './app-groups'
import type { ModuleSwitch } from './module-switch'
import { MODULES } from './modules/registry'

const CHAT = 'open-webui'

const sw = (id: string, running: boolean, names: string[] = [id]) =>
  ({
    id,
    running,
    web: names.map((name) => ({ name, hostname: `${name}.example.org` })),
  }) as unknown as ModuleSwitch

const verdict = {
  services: [
    { owner: { kind: 'module', id: 'immich', name: 'Immich' }, status: 'down', says: 'It died.' },
    { owner: { kind: 'module', id: 'tv', name: 'Jellyfin' }, status: 'down', says: 'One died.' },
  ],
} as unknown as Verdict

describe('the groups of the Apps page', () => {
  const all = entriesOf(
    MODULES,
    [sw('immich', true), sw('tv', true, ['jellyfin', 'radarr']), sw(CHAT, false)],
    verdict,
    ['Ryot'],
  )
  const of = (id: string) => all.find((e) => e.id === id)

  it('puts every service in a group that has a chip', () => {
    for (const e of all) expect(GROUPS.map((g) => g.id)).toContain(e.group)
    expect(of(CHAT)?.group).toBe('ai')
    expect(groupsOf(MODULES).map((g) => g.id)).toContain('media')
  })

  it('says what is wrong with a service, but not with another of its module', () => {
    expect(of('immich')?.state).toEqual({ dot: 'bad', says: 'Down' })
    expect(of('radarr')).toMatchObject({ state: null, href: 'https://radarr.example.org' })
    expect(of('ryot')?.state?.says).toBe('Update ready')
    expect(of(CHAT)).toMatchObject({ state: { says: 'Off' }, href: null })
  })
})
