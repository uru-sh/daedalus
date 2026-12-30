import assert from 'node:assert/strict'
import { globSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { barSvg, dots, NAME } from './dots.ts'
import { hourOf, words } from './scene/hour.ts'
import { drawHouse, type Place } from './scene/house.ts'
import places from './scene/places.json' with { type: 'json' }

const root = new URL('..', import.meta.url).pathname
const PLACES = places as unknown as Record<string, Place>

test('an icon is a square of dots, 32 for apps and computers, 20 for the menu', () => {
  const apps = globSync('nix/modules/**/*.dots.txt', { cwd: root })
  const ours = globSync('look/icons/*.txt', { cwd: root })
  assert.ok(apps.length > 0 && ours.length > 0)
  for (const file of [...apps, ...ours]) {
    const rows = readFileSync(root + file, 'utf8')
      .trimEnd()
      .split('\n')
    const size = file.startsWith('look/') && !/icons\/(app|computer-.*)\.txt$/.test(file) ? 20 : 32
    assert.equal(rows.length, size, file)
    for (const row of rows) assert.match(row, new RegExp(`^[#.]{${size}}$`), file)
  }
})

test('dots become one path, a run of them one piece', () => {
  assert.deepEqual(dots('##.#\n....'), { path: 'M0 0h2v1h-2zM3 0h1v1h-1z', w: 4, h: 2 })
  assert.deepEqual([dots(NAME).w, dots(NAME).h], [24, 12])
  assert.match(barSvg(0.5, 40), /M20 0h1v4h-1z/)
})

test('every place has its two pictures', () => {
  for (const name of Object.keys(PLACES))
    for (const part of ['light', 'marks'])
      readFileSync(`${root}look/scene/places/${name}.${part}.webp`)
})

test('each computer has one window, inside the picture', () => {
  for (const [name, place] of Object.entries(PLACES))
    for (let n = 1; n <= 20; n++) {
      const { windows } = drawHouse(place, Array(n).fill(true))
      assert.deepEqual(
        windows.map((w) => w.i),
        Array.from({ length: n }, (_, i) => i),
        name,
      )
      for (const w of windows)
        assert.ok(w.x >= 0 && w.x + w.w <= place.w && w.y >= 0, `${name} ${w.i}`)
    }
})

test('the hour follows the sun, and a dark page is always night', () => {
  const at = (time: string) => new Date(`2026-03-20T${time}:00Z`)
  const sun = { rise: at('06:00'), set: at('18:00') }
  const hours = ['03:00', '05:30', '07:59', '08:00', '16:59', '17:00', '23:00'].map((t) =>
    hourOf(at(t), sun, false),
  )
  assert.deepEqual(hours, ['dusk', 'dawn', 'dawn', 'day', 'day', 'dusk', 'dusk'])
  assert.equal(hourOf(at('12:00'), sun, true), 'night')
  assert.equal(hourOf(at('12:00'), sun, false, true), 'storm')
})

test('the picture has words', () => {
  assert.match(
    words([
      { name: 'Attic', on: true },
      { name: 'Den', on: false },
    ]),
    /Attic is on, Den is off\.$/,
  )
})
