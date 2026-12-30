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
