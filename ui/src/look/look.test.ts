import { readdirSync, readFileSync } from 'node:fs'
import { expect, it } from 'vitest'
import type { ComputerVerdict } from '../host/controller/generated'
import type { Tile } from '../lib/home-tiles'
import { RUNS } from '../lib/marks'
import type { NodeRow } from '../lib/repo/nodes'
import { firstOf, hasPicture, hasSmall } from './dots'
import { computersOf, fault, tally } from './facts'
import { bayer } from './graph'
import { amount } from './home-computers'
import { idOf, pictureOf } from './mark'
import { lineOf } from './menu'
import { either, LOOK } from './on'

it('is off until somebody turns it on', () => {
  expect(LOOK).toBe(false)
  expect(either('old', 'new')).toBe('old')
})

// The colours as the new look has them, by day and by night (WCAG 2, 1.4.3 and 1.4.11).
const css = readFileSync(`${import.meta.dirname}/../../../look/tokens.css`, 'utf8')
const light = (hex: string) => {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((i) => {
    const c = Number.parseInt(hex.slice(i, i + 2), 16) / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
const of = (name: string, night: number): string => {
  const both = new RegExp(`--${name}: light-dark\\((#\\w{6}), (#\\w{6})\\)`).exec(css)
  const one = both?.[night + 1] ?? new RegExp(`--${name}: (#\\w{6});`).exec(css)?.[1]
  if (one === undefined) throw new Error(`no colour ${name}`)
  return one
}
it.each([
  ['ink', 'paper'],
  ['ink', 'pick'],
  ['muted', 'paper'],
  ['muted', 'pick'],
  ['bad', 'paper'],
  ['bad', 'pick'],
  ['on-gold', 'gold'],
  ['on-gold', 'gold-over'],
  ['on-gold', 'gold-down'],
])('%s on %s can be read by day and by night', (text, under) => {
  for (const night of [0, 1]) {
    const [a = 0, b = 0] = [light(of(text, night)), light(of(under, night))].sort((x, y) => y - x)
    expect((a + 0.05) / (b + 0.05), night === 0 ? 'day' : 'night').toBeGreaterThanOrEqual(4.5)
  }
})

it('shows our own drawing of an app, or the first letter of its name', () => {
  // A module that goes by another name than what it runs has the picture of what it runs.
  const renamed = Object.entries(RUNS).filter(([id, app]) => !hasPicture(id) && hasPicture(app))
  expect(renamed.length).toBeGreaterThan(1)
  for (const [id, app] of renamed) expect(pictureOf(id)).toBe(app)
  expect(hasPicture(pictureOf('nobody-drew-this'))).toBe(false)
  expect([idOf('/icons/ledger'), idOf('/icon-ledger.svg')]).toEqual(['ledger', 'ledger'])
  expect(hasPicture(pictureOf(idOf('/icon.svg')))).toBe(true)
  // Outside accounts too, wherever the file is.
  for (const id of ['cloudflare', 'gmail', 'lemonade', 'claude-code'])
    expect(hasPicture(pictureOf(id)), id).toBe(true)
  expect([hasSmall('github'), hasSmall('gmail')]).toEqual([true, false])
  expect(['recipes', '  élan', '9 lives', '…'].map(firstOf)).toEqual(['R', 'É', '9', '?'])
})

const said = (id: string, status: string, since: number | null = null) =>
  ({ id, name: id, status, says: '', since }) as ComputerVerdict

it('leaves no program of ours to its first letter', () => {
  // Every file a page asks for by its address, less the systems: those are computers (machines.ts).
  const systems = ['apple', 'linux', 'windows', 'watch', 'git']
  const files = readdirSync(`${import.meta.dirname}/../../public`).filter((f) =>
    /^icon[-.]/.test(f),
  )
  const letters = files
    .map(idOf)
    .filter((id) => !systems.includes(id) && !hasPicture(pictureOf(id)))
  expect(letters).toEqual([])
})

it('has a window for each computer: dark asleep or silent, and none for a phone', () => {
  const nodes = [{ id: 'phone', light: true, os: 'ios' }] as unknown as NodeRow[]
  const told = [
    said('den', 'fine'),
    said('air', 'fine', 9),
    said('pc', 'down'),
    said('phone', 'fine'),
  ]
  expect(computersOf('Attic', true, told, nodes).map((c) => [c.name, c.says, c.on])).toEqual([
    ['Attic', 'On', true],
    ['den', 'On', true],
    ['air', 'Asleep', false],
    ['pc', 'No answer', false],
  ])
  expect(computersOf('Attic', false, [], [])[0]?.on).toBe(false)
})

it('counts what runs and what does not', () => {
  const owner = { kind: 'module', id: 'a', name: 'A' } as const
  const tiles: Tile[] = [
    { owner, href: 'https://a', down: false },
    { owner, href: 'https://b', down: true },
    { owner, href: null, down: false },
  ]
  expect(tally(tiles)).toEqual({ running: 1, down: 1 })
})

it.each([
  ['Photos', 'Does not answer since 13:08.', 'Photos does not answer since 13:08.'],
  ['tank', 'It is 91% full.', 'tank is 91% full.'],
  ['Den', 'Den is silent. It was on at noon.', 'Den is silent.'],
  ['Mail', '3 were not sent', 'Mail: 3 were not sent.'],
])('says what is wrong with %s in one sentence', (name, says, one) => {
  expect(fault({ name, says })).toBe(one)
})

it('knows the line of the menu a page belongs to', () => {
  const at = (id: string, more = {}) => ({ place: { id }, thing: null, ...more }) as never
  expect(lineOf(at('home'), '/')).toBe('home')
  expect(lineOf(at('home'), '/problems')).toBe('alerts')
  expect(lineOf(at('here'), '/logs')).toBe('computers')
  expect(lineOf(at('home', { lost: true }), '/x')).toBe(null)
})

it('writes one unit where both amounts have it', () => {
  expect(amount({ used: 2 * 2 ** 40, total: 8 * 2 ** 40 })).toMatch(/^2(\.0)? of 8(\.0)? TB$/)
  expect(amount({ used: 5 * 2 ** 30, total: 2 ** 41 })).toMatch(/GB of 2(\.0)? TB$/)
})

it('has every threshold of the pattern once', () => {
  const all = Array.from({ length: 64 }, (_, i) => bayer(i % 8, Math.floor(i / 8)))
  expect(new Set(all).size).toBe(64)
})
