import { describe, expect, it } from 'vitest'
import type { PlaceAsks, Question } from '../../host/controller/generated'
import type { ModuleSwitch } from '../../lib/module-switch'
import {
  answersOf,
  askingOf,
  asksNow,
  asksWith,
  hintOf,
  isChanged,
  isMissing,
  isNeeded,
  isShut,
  takes,
} from './asks'

const find: Question = {
  id: 'find',
  label: 'Find people',
  yes: true,
  memory: 2048,
  download: 700,
  why: null,
}
const maps: Question = {
  ...find,
  id: 'maps',
  yes: false,
  memory: 1024,
  download: 0,
  why: 'Pictures needs 3 GB of free memory. Old laptop has 1 GB free.',
}

describe('what an app asks before it runs', () => {
  it('says what a yes costs', () => {
    expect(hintOf(find)).toBe('It takes up to 2 GB more memory and 700 MB more to download.')
    expect(hintOf({ ...find, download: 0 })).toBe('It takes up to 2 GB more memory.')
    expect(hintOf({ ...find, memory: 0, download: 0 })).toBeUndefined()
  })
  it('sends every answer that was shown', () => {
    expect(answersOf([find, maps], {})).toEqual({ find: true, maps: false })
    expect(answersOf([find, maps], { find: false })).toEqual({ find: false, maps: false })
  })
  it('sends no answer with a button that shows no question', () => {
    // It was said yes and sent, and no since: "Update" in the same panel sends no old yes.
    const said = { find: true }
    for (const is of ['runs', 'coming', 'leaving'] as const)
      expect(answersOf(asksWith(is, [find, maps]), said)).toEqual({})
    for (const is of ['off', 'stuck'] as const)
      expect(answersOf(asksWith(is, [find, maps]), said)).toEqual({ find: true, maps: false })
  })
  it('lets nobody say a yes that is not possible, and lets one be taken back and given again', () => {
    expect(isShut(find, {})).toBe(false)
    expect(isShut(maps, {})).toBe(true)
    expect(isShut({ ...maps, yes: true }, {})).toBe(false)
    expect(isShut({ ...maps, yes: true }, { maps: false })).toBe(false)
  })
  it('asks for each app that is turned on, and never says no for it in silence', () => {
    const sw = (id: string, questions: Question[], on: Partial<ModuleSwitch> = {}) =>
      ({ id, desired: false, running: false, questions, ...on }) as ModuleSwitch
    const all = [sw('one', [find]), sw('two', []), sw('three', [maps]), sw('four', [find])]
    expect(askingOf({ one: true, two: true, three: true, four: false }, all)).toEqual([
      { id: 'one', questions: [find] },
      { id: 'three', questions: [maps] },
    ])
    expect(asksNow(sw('one', [maps], { desired: true }))).toEqual([maps])
    expect(asksNow(sw('one', [maps]))).toEqual([])
    expect(asksNow(sw('one', [maps], { desired: true, running: true }))).toEqual([])
  })
  it('needs a key only while something that uses it is on', () => {
    const key: PlaceAsks = {
      id: 'key',
      variable: 'KEY',
      required: true,
      questions: ['find', 'maps'],
      text: null,
      url: null,
    }
    expect(isNeeded(key, { find: false, maps: false })).toBe(false)
    expect(isNeeded(key, { find: false, maps: true })).toBe(true)
    expect(isNeeded({ ...key, questions: [] }, {})).toBe(true)
    expect(isNeeded({ ...key, required: false }, { find: true })).toBe(false)
    expect(isMissing([key], { find: true }, { key: ' ' })).toBe(true)
    expect(isMissing([key], { find: true }, { key: 'k' })).toBe(false)
    expect(isMissing([key], { find: true }, {}, ['key'])).toBe(false)
    expect(isMissing([key], { find: false }, {})).toBe(false)
  })
  it('counts what was said yes to', () => {
    const app = { memory: 512, download: 90 }
    expect(takes(app, [find, maps], {})).toEqual({ memory: 2560, download: 790 })
    expect(takes(app, [find, maps], { find: false })).toEqual(app)
    expect(isChanged([find, maps], { find: true })).toBe(false)
    expect(isChanged([find, maps], { find: false })).toBe(true)
  })
})
