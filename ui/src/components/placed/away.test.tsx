import { renderToStaticMarkup } from 'react-dom/server'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { AppPlaces, Is, OthersStay, Question } from '../../host/controller/generated'
import { AnswerAnew } from './questions'
import { Body } from './where'

const NONE = { page: null, failed: null, load: async () => undefined }

vi.mock('@tanstack/react-router', async (all) => ({
  ...(await all<typeof import('@tanstack/react-router')>()),
  useRouter: () => null,
}))
/** What a person said on the page before it is drawn: all that starts empty starts with it. */
const said = vi.hoisted(() => ({ now: {} as Record<string, unknown> }))
vi.mock('react', async (all) => {
  const react = await all<typeof import('react')>()
  const empty = (v: unknown) => JSON.stringify(v) === '{}'
  return { ...react, useState: (v: unknown) => react.useState(empty(v) ? said.now : v) }
})
afterEach(() => {
  said.now = {}
})

const find: Question = {
  id: 'find',
  label: 'Find people',
  yes: true,
  memory: 2048,
  download: 0,
  why: null,
}
const at = (is: Is, data: boolean, othersStay: OthersStay): AppPlaces => ({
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
      questions: [find],
      othersStay,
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
    data,
    deleting: false,
    sent: true,
    entered: [],
    mark: '',
    answers: { find: true },
    disks: {},
    othersWait: false,
  },
})
const page = (is: Is, data: boolean, stay: OthersStay) =>
  renderToStaticMarkup(
    <Body at={at(is, data, stay)} load={async () => undefined} has={NONE} page={false} />,
  ).includes('are away for a minute or more')

// 2560 MB with what it asks, and 512 without.
const SMALL: OthersStay = { from: 0, to: 1024 }
const LARGE: OthersStay = { from: 1024, to: 4096 }

describe('that the other apps are away', () => {
  it('follows the answer a person is giving, before the app is run', () => {
    // Off and with its data, stuck, and nowhere yet: there each computer has its own answers.
    const all: [Is, boolean, Record<string, unknown>][] = [
      ['off', true, { find: false }],
      ['stuck', true, { find: false }],
      ['stuck', false, { k1: { find: false } }],
    ]
    for (const [is, data, no] of all) {
      said.now = {}
      expect([page(is, data, SMALL), page(is, data, LARGE)], is).toEqual([true, false])
      said.now = no
      expect([page(is, data, SMALL), page(is, data, LARGE)], is).toEqual([false, true])
    }
  })
  it('is said of another answer to an app that runs, for a no as well', () => {
    expect([page('runs', true, SMALL), page('runs', true, LARGE)]).toEqual([false, false])
    said.now = { find: false }
    expect([page('runs', true, SMALL), page('runs', true, LARGE)]).toEqual([false, true])
    const here = renderToStaticMarkup(
      <AnswerAnew all={[find]} again away={(now) => now.find === false} send={async () => 0} />,
    )
    expect(here).toContain('Your other apps are away for a minute or more when you change it.')
  })
})
