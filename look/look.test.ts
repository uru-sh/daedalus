import assert from 'node:assert/strict'
import { globSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { barSvg, dots, NAME } from './dots.ts'
import { drawHouse, type Place } from './scene/house.ts'
import { wrong } from './icon/make.ts'
import places from './scene/places.json' with { type: 'json' }
import { type City, hourIn, outside, sunOf, words } from './scene/hour.ts'
import zones from './scene/zones.json' with { type: 'json' }

const root = new URL('..', import.meta.url).pathname
const PLACES = places as unknown as Record<string, Place>

test('an icon is a square of dots, 32 for apps, accounts and computers, 20 for the menu', () => {
  const apps = globSync('nix/{modules,providers}/**/*.dots.txt', { cwd: root })
  const accounts = globSync('look/icons/accounts/*.dots.txt', { cwd: root })
  const small = globSync('look/icons/accounts/small/*.dots.txt', { cwd: root })
  const ours = globSync('look/icons/*.txt', { cwd: root })
  for (const some of [apps, accounts, small, ours]) assert.ok(some.length > 0)
  const seen = new Map<string, string>()
  for (const file of [...apps, ...accounts, ...small, ...ours]) {
    const text = readFileSync(root + file, 'utf8').trimEnd()
    const rows = text.split('\n')
    const big = !file.startsWith('look/') || accounts.includes(file) || file.includes('/computer-')
    const size = big ? 32 : 20
    assert.equal(rows.length, size, file)
    for (const row of rows) assert.match(row, new RegExp(`^[#.]{${size}}$`), file)
    assert.equal(seen.get(text), undefined, `${file} is drawn already`)
    seen.set(text, file)
  }
})

test('a picture has one home, and a small one has its large one', () => {
  const names = globSync('{nix/{modules,providers}/**,look/icons/accounts}/*.dots.txt', { cwd: root }).map(
    (file) => {
      const [folder, name] = file.replace('.dots.txt', '').split('/').slice(-2)
      return name === 'icon' ? folder : name
    },
  )
  assert.deepEqual(names.filter((n, i) => names.indexOf(n) !== i), [])
  for (const file of globSync('*.dots.txt', { cwd: `${root}look/icons/accounts/small` }))
    assert.ok(names.includes(file.replace('.dots.txt', '')), file)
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

test('the picture has words', () => {
  assert.match(
    words([
      { name: 'Attic', on: true },
      { name: 'Den', on: false },
    ]),
    /Attic is on, Den is off\.$/,
  )
})

const at = (zone: string, utc: string, dark = false, wrong = false) =>
  hourIn(new Date(utc), zone, (zones as unknown as Record<string, City>)[zone], dark, wrong)
const clockOf = (m: number) => `${Math.floor(m / 60)}:${String(Math.round(m % 60)).padStart(2, '0')}`

test('the sun of a city, within some minutes of the almanac', () => {
  const sun = (city: City, ahead: number, day: number) => {
    const s = sunOf(city, ahead, day)
    return typeof s === 'string' ? s : `${clockOf(s.rise)} ${clockOf(s.set)}`
  }
  assert.equal(sun([51.5, -0.1], 60, 172), '4:43 21:21') // London, 21 June
  assert.equal(sun([59.9, 10.8], 60, 355), '9:18 15:12') // Oslo, 21 December
  assert.equal(sun([78.2, 15.6], 60, 355), 'never')
  assert.equal(sun([78.2, 15.6], 120, 172), 'always')
})

test('the hour of the picture follows the zone, the theme and the weather', () => {
  assert.equal(at('Europe/London', '2026-06-21T12:00Z'), 'day')
  assert.equal(at('Europe/London', '2026-06-21T04:00Z'), 'dawn')
  assert.equal(at('Europe/London', '2026-06-21T20:00Z'), 'dusk')
  // On light paper the night is dusk; a dark page is always night.
  assert.equal(at('Europe/London', '2026-06-21T00:00Z'), 'dusk')
  assert.equal(at('Europe/London', '2026-06-21T12:00Z', true), 'night')
  assert.equal(at('Europe/London', '2026-06-21T12:00Z', false, true), 'storm')
  assert.equal(at('Europe/London', '2026-06-21T12:00Z', true, true), 'stormnight')
  // The other side of the world at one moment, and a zone without a city.
  assert.equal(at('Pacific/Auckland', '2026-06-21T12:00Z'), 'dusk')
  assert.equal(at('America/Montevideo', '2026-12-30T15:00Z'), 'day')
  assert.equal(at('UTC', '2026-06-21T07:00Z'), 'dawn')
  assert.equal(at('UTC', '2026-06-21T12:00Z'), 'day')
  // Dawn and dusk never cross on a short day, and midnight is no edge.
  assert.equal(outside(719, { rise: 660, set: 780 }), 'dawn')
  assert.equal(outside(721, { rise: 660, set: 780 }), 'dusk')
  assert.equal(outside(10, { rise: 600, set: 1430 }), 'dusk')
})

test('a zone knows its city, also by an older name', () => {
  for (const zone of ['Asia/Calcutta', 'Asia/Kolkata', 'America/Buenos_Aires', 'Europe/Oslo'])
    assert.equal((zones as unknown as Record<string, City>)[zone]?.length, 2, zone)
})

test('every icon is what the drawing gives', () => {
  assert.deepEqual(wrong(), [], 'node look/icon/make.ts writes them')
})

test('the phone, the desktop window and the page that loads have the colours of tokens.css', () => {
  const read = (file: string) => readFileSync(root + file, 'utf8')
  const token = (name: string) => {
    const one = `(#\\w{6})`
    const css = read('look/tokens.css')
    const both = css.match(new RegExp(`--${name}: light-dark\\(${one}, ${one}\\)`))
    const single = css.match(new RegExp(`--${name}: ${one}`))
    const found = both ? both.slice(1, 3) : single ? [single[1], single[1]] : []
    assert.equal(found.length, 2, name)
    return found.map((c) => c.toLowerCase())
  }
  const swift = read('ios/Packages/DaedalusKit/Sources/DaedalusFeature/Look.swift')
  const colours = [...swift.matchAll(/static let (\w+) = Pair\(0x(\w{6}), 0x(\w{6})\)/g)]
  assert.ok(colours.length > 5)
  for (const [, name, day, night] of colours)
    assert.deepEqual(
      [`#${day}`, `#${night}`].map((c) => c.toLowerCase()),
      token(name.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)),
      name,
    )
  // What is seen before a page has loaded, in each of its windows.
  const window = read('agent/app/src/look.rs').match(/PAPER: \[u32; 2\] = \[0x(\w{6}), 0x(\w{6})\]/)
  assert.deepEqual(window?.slice(1).map((c) => `#${c}`), token('paper'))
  const page = read('controller-web/new/head.html')
  for (const c of token('paper')) assert.ok(page.includes(`background:${c}`), c)
  assert.deepEqual(
    JSON.parse(read('controller-web/new/manifest.webmanifest')).background_color,
    token('paper')[0],
  )
})
