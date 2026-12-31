import { expect, test } from 'vitest'
import { today } from './before.ts'

test('an answer of a home of 0.51 reads in the words of today', () => {
  const here = { name: 'box', holds: ['settings', 'sign-in', 'database', 'door', 'builds'] }
  expect(today('machine.list', { here })).toMatchObject({
    here: { duties: ['settings', 'sign-in'] },
  })
  const controller = { holds: ['settings'], capabilities: ['tools'] }
  expect(today('tab.read', { kind: 'system', data: { tab: 'host', controller } })).toMatchObject({
    data: { controller: { duties: ['settings'], offers: ['tools'] } },
  })
  const roles = { database: { provider: 'a-database' } }
  expect(
    today('roles.list', { roles, modules: { 'a-database': { provides: ['database'] } } }),
  ).toMatchObject({ offers: roles, modules: { 'a-database': { offers: ['database'] } } })
})

test('today’s own words stand', () => {
  const here = { duties: ['sign-in'], holds: ['settings'] }
  expect(today('machine.list', { here })).toEqual({ here })
  expect(today('machine.list', { here: null })).toEqual({ here: null })
  expect(today('roles.list', null)).toBeNull()
  expect(today('tab.read', { kind: 'media', data: { tab: 'x' } })).toEqual({
    kind: 'media',
    data: { tab: 'x' },
  })
})

test('how an app stands, from a home of 0.51', () => {
  const at = (more: object) => ({ now: 'runs', said: null, refused: null, ...more })
  expect(
    today('apps.placed', [
      at({}),
      at({ now: 'waiting' }),
      at({ now: 'waiting', said: 'No internet.' }),
      at({ now: 'starting', said: 'At it' }),
      at({ now: 'refused', refused: 'No room.' }),
    ]),
  ).toMatchObject([
    { is: 'runs', next: null, why: null },
    { is: 'coming', next: null, why: null },
    { is: 'coming', next: null, why: { word: 'no_internet', says: 'No internet.' } },
    { is: 'coming', next: 'At it', why: null },
    { is: 'stuck', next: null, why: { word: 'failed', says: 'No room.' } },
  ])
  expect(today('apps.places', { placed: null })).toEqual({ placed: null })
  expect(today('apps.places', { placed: at({}) })).toMatchObject({ placed: { is: 'runs' } })
  const apps = [{ stands: 'offered' }, { stands: 'coming' }, { stands: 'offered', is: 'stuck' }]
  expect(today('home.own', { apps })).toMatchObject({
    apps: [{ is: 'off' }, { is: 'coming' }, { is: 'stuck' }],
  })
})
