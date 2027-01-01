import { describe, expect, it } from 'vitest'
import { AGENT_VERSION, RELEASE } from '../../host/controller/generated/constants'
import type { Machine } from '../dashboard/machines'
import type { NodeRow } from '../repo/nodes'
import { called, newer, newsOf, updateAllOf, versionOf, waiting, waitsForPress } from './updates'

const machine = (
  id: string,
  over: { running: string; ready?: string | null; pin?: string; light?: boolean; state?: string },
): Machine =>
  ({
    node: {
      id,
      name: id,
      light: over.light ?? false,
      state: over.state ?? 'approved',
      agentVersion: over.running,
      policy: over.pin === undefined ? {} : { agentPin: over.pin },
    } as unknown as NodeRow,
    pending: null,
    status: { version: over.running, update_ready: over.ready ?? null },
    shape: null,
  }) as unknown as Machine

describe("one computer's update", () => {
  it('reads versions with build metadata dropped, and compares them as numbers', () => {
    expect(versionOf('0.40.0+g1a2b')).toEqual([0, 40, 0])
    expect(versionOf('nonsense')).toBeNull()
    expect(newer('0.40.10', '0.40.9')).toBe(true)
    expect(newer('0.40.0', '0.40.0')).toBe(false)
    expect(newer('0.39.4', '0.40.0')).toBe(false)
  })

  it('waits only for a press nobody made yet', () => {
    const s = (over: object) =>
      ({ version: '0.45.0', update_ready: '0.46.0', restart_pending: false, ...over }) as never
    expect(waiting(s({}), null)).toBe('0.46.0')
    expect(waiting(s({}), '0.46.0')).toBeNull()
    expect(waiting(s({ restart_pending: true }), null)).toBeNull()
    expect(waiting(s({ update_ready: null }), null)).toBeNull()
    expect(waiting(null, null)).toBeNull()
  })

  it('offers the bridge where the list of the computer no longer has it', () => {
    const s = (over: object) =>
      ({ version: '0.52.0', update_ready: null, restart_pending: false, ...over }) as never
    expect(waiting(s({}), null, '0.53.0')).toBe('0.53.0')
    expect(waiting(s({}), '0.53.0', '0.53.0')).toBeNull()
    expect(waiting(s({ version: '0.53.0' }), null, '0.53.0')).toBeNull()
    const late = machine('late', { running: '0.52.0' })
    const all = [late, machine('on', { running: '0.60.0' })]
    expect(updateAllOf(all, '0.53.0')).toEqual({
      version: '0.53.0',
      targets: [{ id: 'late', name: 'late', running: '0.52.0' }],
    })
    expect(updateAllOf(all, null)).toBeNull()
  })

  it('offers the second bridge to whoever the first did not move, and to nobody who moved', () => {
    const s = (agent: string) =>
      ({ version: '0.53.0', agent, update_ready: null, restart_pending: false }) as never
    expect(waiting(s('daedalus-agent'), null, '0.55.0')).toBe('0.55.0')
    expect(waiting(s('uru'), null, '0.55.0')).toBeNull()
  })

  it('says which wait for a press: the ones from before each decided for itself, and those told to', () => {
    const s = (version: string, manual_updates = false) => ({ version, manual_updates }) as never
    expect(waitsForPress(s('0.41.0'))).toBe(true)
    expect(waitsForPress(s('0.38.0'))).toBe(false)
    expect(waitsForPress(s('0.45.0'))).toBe(false)
    expect(waitsForPress(s('0.45.0', true))).toBe(true)
  })
})

describe('what people call a version', () => {
  const mac = { releases: { '90.47.0': '90.6' } }
  it('is the release, as the computer that has the build says', () => {
    expect(called('90.47.0', mac)).toBe('90.6')
    expect(called('90.47.0+gabc', null, mac)).toBe('90.6')
    expect(called(AGENT_VERSION)).toBe(RELEASE)
  })
  it('is the build where nobody says, as an agent from before names does not', () => {
    expect(called('90.46.0', mac)).toBe('90.46.0')
    expect(called('90.46.0', {})).toBe('90.46.0')
  })
})

describe('what is new on a computer', () => {
  const of = (text: string) => ({ before: ['Read this.'], new: [text], of: 1, all: 'https://x' })
  const notes = { '90.47.0': of('Now.'), '90.48.0': of('Next.') }
  const at = { version: '90.47.0', update_available: null, update_ready: null, notes }
  it('is of the version that comes, with what to know before', () => {
    expect(newsOf({ ...at, update_available: '90.48.0' })).toEqual({
      build: '90.48.0',
      notes: notes['90.48.0'],
    })
  })
  it('is of the one that runs once nothing comes, and there is no before any more', () => {
    expect(newsOf(at)?.notes).toEqual({ ...notes['90.47.0'], before: [] })
    expect(newsOf({ ...at, notes: {} })).toBeNull()
  })
})

describe('update all', () => {
  it('asks for the newest any has ready, of every computer let in that hears it and runs older', () => {
    const offer = updateAllOf([
      machine('mac', { running: '0.40.0', ready: '0.41.0' }),
      machine('pc', { running: '0.40.1', ready: '0.40.2' }),
      machine('done', { running: '0.40.0', ready: '0.41.0', pin: '0.41.0' }),
      machine('new', { running: '0.41.0' }),
      machine('old', { running: '0.38.0' }),
      machine('phone', { running: '0.40.0', light: true }),
      machine('gone', { running: '0.40.0', state: 'revoked' }),
    ])
    expect(offer?.version).toBe('0.41.0')
    expect(offer?.targets.map((t) => t.id)).toEqual(['mac', 'pc'])
  })

  it('asks nothing when nobody has a newer one ready', () => {
    expect(updateAllOf([machine('mac', { running: '0.40.0' })])).toBeNull()
    expect(updateAllOf([machine('mac', { running: '0.41.0', ready: '0.41.0' })])).toBeNull()
  })
})
