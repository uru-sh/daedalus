import { expect, it } from 'vitest'
import type { StatusDocument } from '../../host/controller/generated'
import { headline, howIs, kindFor, sixHours, usually, versionNote, whatIs } from './facts'

const NOW = Date.parse('2026-12-30T12:00:00Z')
const seen = {
  connected: false,
  away: 'slept',
  lastSeenAt: '2026-12-30T01:12:00Z',
  light: false,
} as const

it('draws a computer by its form, and an old Mac by its name', () => {
  expect(kindFor({ os: 'linux', form: 'laptop', name: 'Den' })).toBe('laptop')
  expect(kindFor({ os: 'macos', form: 'desktop', model: 'Mac mini', name: 'Den' })).toBe('mini')
  expect(kindFor({ os: 'macos', name: 'MacBook of Ana' })).toBe('laptop')
  expect(whatIs({ os: 'macos', form: 'laptop', name: 'Air' })).toBe('Laptop, macOS')
  expect(whatIs({ os: 'watchos', name: 'Hers' })).toBe('Watch')
})

it('calls only one that should answer a fault', () => {
  expect(howIs(seen, null, NOW)).toMatchObject({ word: 'Asleep', bad: false })
  expect(howIs({ ...seen, away: 'no-answer' }, null, NOW)).toMatchObject({
    word: 'Does not answer',
    bad: true,
  })
  expect(howIs({ ...seen, connected: null }, null, NOW).says).toBe('Not known now')
  expect(howIs({ ...seen, connected: true }, 7200, NOW).says).toBe('On for 2 h')
  expect(howIs({ ...seen, light: true }, null, NOW).says).toMatch(/^Last open /)
})

it('says in one line who is on, and names the rest while they are few', () => {
  const on = howIs({ ...seen, connected: true }, null, NOW)
  const asleep = howIs(seen, null, NOW)
  const silent = howIs({ ...seen, away: 'no-answer' }, null, NOW)
  const of = (...hows: (typeof on)[]) =>
    headline(hows.map((how, i) => ({ name: `C${String(i + 1)}`, how })))
  expect(of(on, on, asleep)).toBe('2 are on. C3 is asleep.')
  expect(of(on, silent)).toBe('C1 is on. C2 does not answer.')
  expect(of(on, asleep, asleep, silent)).toBe('C1 is on. 2 are asleep or off. 1 does not answer.')
  expect(of(asleep)).toBe('None is on. C1 is asleep.')
})

it('says of a version only what there is to know', () => {
  const s = (x: object) =>
    ({ version: '0.61.0', restart_pending: false, update_ready: null, ...x }) as StatusDocument
  expect(versionNote(s({ restart_pending: true }))).toBe('Restarts on the new one')
  expect(versionNote(s({ update_ready: '9.9.0' }))).toMatch(/ (comes soon|is ready)$/)
})

it('puts the gap where nothing was read', () => {
  expect(sixHours([1, 2], true).slice(-3)).toEqual([null, 1, 2])
  expect(sixHours([1, 2], false).slice(0, 3)).toEqual([1, 2, null])
  expect(sixHours([1], true)).toHaveLength(180)
})

it('says what is usual, and when the highest was if that is known', () => {
  const values = [...Array.from({ length: 19 }, () => 10), 62]
  expect(usually(values, NOW, true)).toMatch(/^Usually 10%\. Highest \d\d:\d\d, 62%\.$/)
  expect(usually(values, NOW, false)).toBe('Usually 10%. Highest 62%.')
  expect(usually([1, 2], NOW, true)).toBeNull()
})
