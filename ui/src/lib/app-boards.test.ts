import { afterEach, describe, expect, it } from 'vitest'
import { frontOf, missing, pointsOf, rowsOf, taken, written } from './app-boards'
import { boardsOf, keepFolders } from './folders'
import type { ModuleManifest } from './modules/manifest'
import type { PageValues } from './operation-types'

const values: PageValues = {
  reads: {
    all: { late: 2, last: [{ title: 'Buy salt' }, null, ['x'], 'y'] },
    tests: {
      all: [
        { at: '2026-12-28T10:00:00Z', down: 300 },
        { at: '2026-12-28T09:00:00Z', down: 280 },
        { at: null, down: 1 },
        { at: '2026-12-28T08:00:00Z', down: null },
        { at: 'never', down: 5 },
      ],
    },
    gone: null,
  },
  noKey: ['keyed'],
}

describe('the boards of an app that is a folder', () => {
  afterEach(() => keepFolders([]))

  it('finds a value, and a row only where there is one', () => {
    expect(taken(values, 'all.late')).toBe(2)
    expect(taken(values, 'gone.late')).toBeNull()
    expect(taken(null, 'all.late')).toBeNull()
    expect(rowsOf(values, 'all.last')).toEqual([{ title: 'Buy salt' }])
    expect(rowsOf(values, 'all.late')).toEqual([])
  })

  it('writes a value as text, whatever an app answers', () => {
    expect(written(1536, 'bytes')).toBe('1.5 KB')
    expect(written(93.4, 'mbps')).toBe('93 Mbps')
    expect(written(1234.5)).toBe('1,234.5')
    expect(written(false)).toBe('No')
    // What was not read is no zero, and what is no value is not shown.
    for (const none of [null, undefined, '', { a: 1 }, ['a']]) expect(written(none)).toBe('—')
    expect(written('<img src=x onerror=alert(1)>')).toBe('<img src=x onerror=alert(1)>')
  })

  it('draws a chart from the oldest to the newest, of what has a moment and a number', () => {
    const line = { name: 'Down', rows: 'tests.all', at: 'at', value: 'down' }
    expect(pointsOf(values, line).map((p) => p.value)).toEqual([280, 300])
    const epoch = { reads: { tests: { all: [{ at: 1_798_000_000, down: 1 }] } }, noKey: [] }
    expect(pointsOf(epoch, line)[0]?.time).toBe(1_798_000_000_000)
  })

  it('says why a board is not whole, and only of what it shows', () => {
    const board = (value: string) => ({ title: 'A', facts: [{ name: 'B', value }] })
    expect(missing(board('all.late'), values, 'Notes')).toBeNull()
    expect(missing(board('gone.n'), values, 'Notes')).toBe('Notes did not answer.')
    expect(missing(board('keyed.n'), values, 'Notes')).toContain('has none for it yet')
  })

  it('takes a board from the home only as it should be', () => {
    const notes = { id: 'notes', name: 'Notes', about: 'Keeps', category: 'network' }
    keepFolders([{ ...notes, boards: [{ title: 'A', facts: 'x' }, { title: 7 }, { title: 'B' }] }])
    expect(boardsOf('notes').map((b) => b.title)).toEqual(['B'])
    expect(boardsOf('nobody')).toEqual([])
  })

  it('stands on the first page of its place when it says so, and while it is on', () => {
    const app = { id: 'notes', name: 'Notes', about: 'Keeps', category: 'network' }
    const network = (off: boolean) =>
      [
        { id: 'network', tabs: [{ id: 'notes', label: 'Notes', off }] },
      ] as unknown as ModuleManifest[]
    keepFolders([{ ...app, boards: [{ title: 'A' }] }])
    expect(frontOf(network(false), 'network')).toEqual([])
    keepFolders([{ ...app, boards: [{ title: 'A', front: true }] }])
    expect(frontOf(network(false), 'network').map((f) => f.folder.id)).toEqual(['notes'])
    expect(frontOf(network(true), 'network')).toEqual([])
    expect(frontOf(network(false), 'media')).toEqual([])
  })
})
