import { describe, expect, it } from 'vitest'
import { keepFolders, notYet } from './folders'
import { isDrawn, MODULES } from './modules/registry'
import { allPages, HERE, itemsOf, PLACES, pagesOf, placeOf, SETTINGS, servicesOf } from './places'

const EVERY = [...PLACES, HERE, SETTINGS]

describe('the map of the interface', () => {
  it('reaches every page from exactly one item', () => {
    const reached = EVERY.flatMap((p) => itemsOf(p, MODULES).flatMap((x) => x.pages))
    const keys = reached.map((p) => p.key)
    expect(new Set(keys).size).toBe(keys.length)
    expect([...keys].sort()).toEqual(
      allPages(MODULES)
        .map((p) => p.key)
        .sort(),
    )
  })

  it('names each page once', () => {
    const named = EVERY.flatMap((p) => p.items.flatMap((i) => i.pages))
    expect(new Set(named).size).toBe(named.length)
  })

  it('gives a page no one planned for its category’s item, and an unknown category a home', () => {
    expect(placeOf('media/new').map((x) => x.id)).toEqual(['apps', 'media'])
    expect(placeOf('system/new').map((x) => x.id)).toEqual(['here', 'system'])
    expect(placeOf('garden/roses').map((x) => x.id)).toEqual(['apps', 'household'])
    expect(placeOf('/computers/home/typed-by-hand').map((x) => x.id)).toEqual(['here', 'overview'])
    for (const m of MODULES) expect(placeOf(`${m.id}/new`)[1].label).not.toBe('')
  })

  it('puts a page of a module it does not name last in the row', () => {
    const media = MODULES.filter((m) => m.id === 'media').map((m) => ({
      ...m,
      tabs: [{ id: 'music', label: 'Music' }, ...m.tabs],
    }))
    const labels = pagesOf(placeOf('media/music')[1], media).map((p) => p.label)
    expect(labels.slice(0, 2)).toEqual(['Media', 'Jellyfin'])
    expect(labels.at(-1)).toBe('Music')
  })

  it('gives an app that is only a folder a page, with what its folder says it is', () => {
    const says = [
      'Clock brings a page.json. This home does not draw it yet, and shows the page every app has',
    ]
    keepFolders([{ id: 'clock', name: 'Clock', about: 'Tells the time', category: 'home', says }])
    const home = MODULES.filter((m) => m.id === 'home').map((m) => ({
      ...m,
      tabs: [{ id: 'clock', label: 'Clock' }],
    }))
    expect(servicesOf(home)).toMatchObject([
      { id: 'clock', name: 'Clock', line: 'Tells the time', module: 'clock' },
    ])
    expect(isDrawn('home', 'clock')).toBe(false)
    expect(notYet('clock')).toEqual([`${says[0]}.`])
    keepFolders([])
  })

  it('knows which tabs a page of ours draws', () => {
    for (const m of MODULES) for (const t of m.tabs) expect(isDrawn(m.id, t.id)).toBe(true)
  })

  it('has no two pages of one name in a row of tabs', () => {
    for (const place of EVERY)
      for (const { item, pages } of itemsOf(place, MODULES)) {
        const labels = pages.map((p) => p.label)
        expect(new Set(labels).size, item.label).toBe(labels.length)
      }
  })
})
