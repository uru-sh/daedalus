import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import type { AppPlaces, Is } from '../../host/controller/generated'
import { Body } from './where'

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
  without: [],
  asks: [],
  notHeld: null,
  newer: false,
  computers: [
    {
      id: 'k1',
      name: 'Kitchen',
      reached: true,
      why: null,
      questions: [
        { id: 'find', label: 'Find people', yes: true, memory: 0, download: 0, why: null },
      ],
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
    ...more,
  },
})
const shown = (places: AppPlaces) =>
  renderToStaticMarkup(<Body at={places} load={async () => undefined} page={false} />)

describe('an app on another computer', () => {
  it('asks its questions wherever another answer is possible', () => {
    const asking: Is[] = ['runs', 'coming', 'off', 'stuck']
    for (const is of asking) expect(shown(at(is)), is).toContain('Find people')
    // It could not start for a yes: it is asked again beside the computers.
    expect(shown(at('stuck', { data: false }))).toContain('Find people')
    expect(shown(at('leaving'))).not.toContain('Find people')
    expect(shown(at('off', { gone: true }))).not.toContain('Find people')
  })
})
