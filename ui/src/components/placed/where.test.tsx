import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import type { AppPlaces, Is } from '../../host/controller/generated'
import { Body } from './where'

const NONE = { page: null, failed: null, load: async () => undefined }

vi.mock('@tanstack/react-router', async (all) => ({
  ...(await all<typeof import('@tanstack/react-router')>()),
  useRouter: () => null,
}))

const at = (is: Is, more: Partial<NonNullable<AppPlaces['placed']>> = {}): AppPlaces => ({
  app: 'pictures',
  name: 'Pictures',
  private: false,
  server: 'Server',
  there: null,
  elsewhere: null,
  cannot: [],
  brings: [],
  without: [],
  asks: [],
  notHeld: null,
  newer: false,
  memory: 512,
  computers: [
    {
      id: 'k1',
      name: 'Kitchen',
      reached: true,
      why: null,
      questions: [
        { id: 'find', label: 'Find people', yes: true, memory: 2048, download: 0, why: null },
      ],
      othersStay: null,
      disks: null,
      libraries: [],
    },
  ],
  placed: {
    app: 'pictures',
    name: 'Pictures',
    computer: 'k1',
    computerName: 'Kitchen',
    gone: false,
    reached: true,
    is,
    next: null,
    why: null,
    data: true,
    deleting: false,
    sent: true,
    entered: [],
    mark: '',
    answers: { find: true },
    disks: {},
    othersWait: false,
    ...more,
  },
})
const shown = (places: AppPlaces) =>
  renderToStaticMarkup(<Body at={places} load={async () => undefined} has={NONE} page={false} />)

describe('an app on another computer', () => {
  it('says before it that the other apps there are away', () => {
    const page = (is: Is, to: number, more = {}, newer = false) => {
      const all = at(is, more)
      const computers = all.computers.map((c) => ({ ...c, othersStay: { from: 0, to } }))
      return shown({ ...all, newer, computers })
    }
    // Its answer now is a yes, so it asks for 2560 MB.
    for (const is of ['off', 'stuck'] as const) {
      expect(page(is, 2559), is).toContain('Your other apps on Kitchen are away')
      expect(page(is, 2560), is).not.toContain('are away')
    }
    expect(page('stuck', 2559, { data: false })).toContain('Your other apps there are away')
    expect(page('runs', 2559)).not.toContain('are away')
    expect(page('runs', 2559, {}, true)).toContain('when you update it')
    // What was said last does not count where the answers are known.
    expect(page('off', 2560, { othersWait: true })).not.toContain('are away')
  })
  it('asks its questions wherever another answer is possible', () => {
    const asking: Is[] = ['runs', 'coming', 'off', 'stuck']
    for (const is of asking) expect(shown(at(is)), is).toContain('Find people')
    // It could not start for a yes: it is asked again beside the computers.
    expect(shown(at('stuck', { data: false }))).toContain('Find people')
    expect(shown(at('leaving'))).not.toContain('Find people')
    expect(shown(at('off', { gone: true }))).not.toContain('Find people')
  })
  it('has a field for what a yes needs, also while the app is off or stuck', () => {
    const key = {
      id: 'key',
      variable: 'KEY',
      required: true,
      questions: ['find'],
      text: null,
      url: null,
    }
    const page = (is: Is, more = {}) => shown({ ...at(is, more), asks: [key] })
    for (const is of ['off', 'stuck', 'runs'] as const)
      expect(page(is), is).toContain('type="password"')
    expect(page('coming')).not.toContain('type="password"')
    // Nothing is sent before it is there.
    const run = />Run it again</
    const shut = /<button[^>]* disabled=""[^>]*>Run it again</
    expect(page('off')).toMatch(shut)
    expect(page('off', { entered: ['key'] })).toMatch(run)
    expect(page('off', { entered: ['key'] })).not.toMatch(shut)
  })
})
