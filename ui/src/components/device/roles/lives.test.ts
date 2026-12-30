import { expect, it } from 'vitest'
import type { LivesApp, LivesOn } from '../../../host/controller/generated'
import { besides, noteOf } from './lives'

const on = (more: Partial<LivesOn>): LivesOn => ({
  id: 'c1',
  name: 'studio',
  database: false,
  door: false,
  apps: [],
  ...more,
})
const app = (more: Partial<LivesApp>): LivesApp => ({
  app: 'memos',
  name: 'Memos',
  parts: [],
  off: false,
  moved: 0,
  ...more,
})

it('says what a computer has beside its apps', () => {
  const first = on({ id: null, database: true, door: true })
  expect(besides(first, ['settings', 'sign-in'])).toBe(
    'Has the settings, sign-in, a database and a door',
  )
  // The duties are the first computer's.
  expect(besides(on({ door: true }), ['settings'])).toBe('Has a door')
  expect(besides(on({}), [])).toBe('It runs no apps')
})

it('says of an app only what is worth knowing', () => {
  expect(noteOf(app({}))).toBeNull()
  expect(noteOf(app({ moved: 1 }))).toBe('moved once')
  expect(noteOf(app({ parts: ['web', 'worker'], off: true, moved: 3 }))).toBe(
    'off, its data is here · web · worker · moved 3 times',
  )
})
