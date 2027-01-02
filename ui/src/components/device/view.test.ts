import { expect, it } from 'vitest'
import type { StatusDocument, Telemetry } from '../../host/controller/generated'
import type { NodeSystemData } from '../../lib/dashboard/node-system'
import { standing, stopped } from './view'

const disk = (name: string | null, free_bytes: number) => ({
  name,
  mount: '/data',
  free_bytes,
  total_bytes: 500e9,
})
const of = (disks: ReturnType<typeof disk>[]) =>
  standing({
    here: null,
    d: {
      node: { state: 'approved', connected: true },
      status: { hold_error: 'It cannot.', rolled_back: null } as StatusDocument,
      telemetry: { disks, services: [] } as unknown as Telemetry,
    } as NodeSystemData,
  })

it('says a full disk before all else, and what to do', () => {
  expect(of([disk('Photos', 400e9), disk(null, 20e6)])).toEqual({
    dot: 'bad',
    words: '/data is full',
    sub: 'Make room on it, and everything goes on by itself.',
    at: { tab: 'machine', part: 'storage' },
  })
  expect(of([disk('Photos', 400e9)]).words).toBe('It cannot be kept awake')
})

it('names a program that stopped', () => {
  expect(stopped([{ name: 'spooler', display: 'Print Spooler' }])).toBe('Print Spooler has stopped')
  expect(stopped([{ name: 'spooler', display: null }])).toBe('spooler has stopped')
})

it('says over every page that no app runs, or that one waits for its disk', () => {
  const library = { name: 'Photos', away: true, runs: true }
  const apps = (containers: object) =>
    standing({
      here: null,
      d: {
        node: { state: 'approved', connected: true },
        status: {
          hold_error: null,
          rolled_back: null,
          containers: { on: true, problem: null, apps: [], libraries: [], ...containers },
        } as unknown as StatusDocument,
        telemetry: null,
      } as NodeSystemData,
    })
  expect(apps({ problem: 'The disk file is damaged.' })).toEqual({
    dot: 'bad',
    words: 'Its apps do not run',
    sub: 'The disk file is damaged.',
    at: { tab: 'work' },
  })
  const running = [{ runs: [{ running: true }] }] as never
  expect(apps({ problem: 'Too little room.', apps: running }).words).toBe('Its apps need a look')
  expect(apps({ libraries: [library] }).words).toBe('Photos waits for its disk')
  // Of an app that is gone, nothing waits. Nor where apps are switched off.
  expect(apps({ libraries: [{ ...library, runs: false }] }).dot).toBe('ok')
  expect(apps({ on: false, problem: 'x' }).dot).toBe('ok')
  expect(apps({}).dot).toBe('ok')
})
