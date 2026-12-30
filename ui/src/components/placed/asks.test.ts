import { describe, expect, it } from 'vitest'
import type { Question } from '../../host/controller/generated'
import { answersOf, hintOf, isChanged, isShut, takes } from './asks'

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
  it('lets nobody say a yes that is not possible, and lets one be taken back', () => {
    expect(isShut(find, {})).toBe(false)
    expect(isShut(maps, {})).toBe(true)
    expect(isShut({ ...maps, yes: true }, {})).toBe(false)
    expect(isShut({ ...maps, yes: true }, { maps: false })).toBe(true)
  })
  it('counts what was said yes to', () => {
    const app = { memory: 512, download: 90 }
    expect(takes(app, [find, maps], {})).toEqual({ memory: 2560, download: 790 })
    expect(takes(app, [find, maps], { find: false })).toEqual(app)
    expect(isChanged([find, maps], { find: true })).toBe(false)
    expect(isChanged([find, maps], { find: false })).toBe(true)
  })
})
