import type { ReactNode } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import type { AddressPage } from '../../host/controller/generated'
import { ADDRESS, IN, JOB, LEFT, PAGE, PHOTOS } from './made-up'
import { Phones } from './opened'
import { Screens } from './page'
import { AddressRow } from './row'
import { filled, internetOf, labelOf, SAYING, screenOf, soon, standsOf } from './words'

vi.mock('@tanstack/react-router', async (all) => ({
  ...(await all<typeof import('@tanstack/react-router')>()),
  useRouter: () => null,
  Link: ({ children }: { children: ReactNode }) => <a href="/">{children}</a>,
}))

const load = async () => undefined
const words = (html: string) =>
  html
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;/g, "'")
    .replace(/\s+/g, ' ')
const shown = (page: AddressPage | null, app = 'photos') =>
  words(renderToStaticMarkup(<Screens app={app} has={{ page, failed: null, load }} />))
const row = (page: AddressPage | null) =>
  words(
    renderToStaticMarkup(
      <AddressRow app="photos" name="Photos" has={{ page, failed: null, load }} />,
    ),
  )
const open = (more = {}) => ({
  ...PAGE,
  apps: [{ ...PHOTOS, address: { ...ADDRESS, ...more } }],
})

describe('the line on an app', () => {
  it('says none, and nothing where no address can be had', () => {
    expect(row(PAGE)).toContain('Address on the internet: none')
    expect(row(null)).toBe('')
    expect(row({ ...PAGE, offered: false })).toBe('')
    expect(row({ ...PAGE, apps: [] })).toBe('')
    expect(row({ ...PAGE, apps: [{ ...PHOTOS, runs: false }] })).toBe('')
  })
  it('says that it is open, to whom, and who came last', () => {
    const text = row(open())
    expect(text).toContain('Open to the internet · only with a key · no visit yet')
    expect(text).toContain('Close it now')
    expect(row(open({ last: 1_700_000_000 }))).toMatch(/last visit .*\d\d:\d\d/)
  })
  it('can be closed also where this home offers none', () => {
    expect(row({ ...open(), offered: false })).toContain('Close it now')
    // Nor does it close because its app does not run.
    const stuck = [{ ...open().apps[0], runs: false }] as typeof PAGE.apps
    expect(row({ ...PAGE, apps: stuck })).toContain('Close it now')
  })
  it('never calls one open that was cut off', () => {
    const text = row(open({ open: false, again: true }))
    expect(text).toContain('Closed to the internet')
    expect(text).not.toContain('Open to')
  })
  it('says which name is left in Cloudflare', () => {
    expect(row({ ...PAGE, left: [LEFT] })).toContain(
      'The name photos.example.com is still in Cloudflare.',
    )
  })
})

describe('which screen is due', () => {
  const at = (page: AddressPage) => screenOf(page, 'photos').at
  it('goes from the first question to an open app', () => {
    expect(at(PAGE)).toBe('begin')
    const going = { ...PAGE.signIn, is: 'going' as const, page: 'https://dash.example/' }
    expect(at({ ...PAGE, signIn: going })).toBe('sign-in')
    expect(at({ ...PAGE, signIn: IN })).toBe('choose')
    expect(at({ ...PAGE, signIn: { ...PAGE.signIn, is: 'used' }, job: JOB })).toBe('making')
    expect(at({ ...open(), job: { ...JOB, over: true } })).toBe('open')
  })
  it('asks for a new sign-in after a cut', () => {
    expect(at(open({ open: false, again: true }))).toBe('begin')
    expect(at(open({ again: true }))).toBe('begin')
    const starts = [{ ...open({ open: false, again: true }).apps[0], runs: false }]
    expect(at({ ...PAGE, apps: starts as typeof PAGE.apps })).toBe('begin')
  })
  it('asks about the first home before anything else', () => {
    const job = { ...JOB, over: true, copy: ['photos.example.com'] }
    expect(at({ ...PAGE, signIn: IN, job })).toBe('copy')
  })
  it('takes a closed name away, also of an app that is gone', () => {
    expect(at({ ...PAGE, left: [LEFT] })).toBe('left')
    expect(at({ ...PAGE, apps: [], left: [LEFT], signIn: IN })).toBe('remove')
    expect(at({ ...PAGE, left: [LEFT], job: { ...JOB, app: null, step: 'removing' } })).toBe(
      'making',
    )
  })
  it('makes nothing from what cannot be read, or on a computer that cannot', () => {
    expect(at({ ...open(), broken: 'No.' })).toBe('broken')
    const cannot = { ...PAGE, signIn: IN, apps: [{ ...PHOTOS, cannot: 'It is asleep.' }] }
    expect(at(cannot)).toBe('cannot')
    expect(at({ ...PAGE, apps: [{ ...PHOTOS, runs: false }] })).toBe('cannot')
    expect(at({ ...PAGE, apps: [] })).toBe('missing')
  })
  it('waits for the address of another app', () => {
    expect(at({ ...PAGE, job: { ...JOB, app: 'other' } })).toBe('busy')
    expect(soon({ ...PAGE, job: { ...JOB, app: 'other' } })).toBe(true)
    expect(standsOf({ ...PAGE, job: { ...JOB, app: 'other' } }, 'photos').is).toBe('none')
  })
})

describe('what is said', () => {
  it('before the yes: what Cloudflare reads, the account, and who can open it', () => {
    const text = shown({ ...PAGE, signIn: IN })
    for (const said of [
      'Cloudflare can read what passes, your passwords too.',
      'From away, a file over 100 MB does not arrive.',
      "Cloudflare's free plan is not meant for video or many pictures.",
      'It works while Mac mini is awake.',
      'In the account The Fields',
      'Only with my key. Strangers see a closed door.',
      'It forgets this sign-in when you are done.',
    ])
      expect(text).toContain(said)
    expect(text).not.toContain('second factor')
  })
  it('of the second factor where only ports are walled', () => {
    const apps = [{ ...PHOTOS, byPort: true }]
    expect(shown({ ...PAGE, signIn: IN, apps })).toContain('second factor')
  })
  it('that another name takes a new key', () => {
    const before = { ...LEFT, name: 'pictures.example.com' }
    const text = shown({ ...PAGE, signIn: IN, left: [before] })
    expect(text).toContain('every phone and browser needs a new one')
  })
  it('that a name is used by something else', () => {
    const job = { ...JOB, over: true, taken: true, error: 'x' }
    expect(shown({ ...PAGE, signIn: IN, job })).toContain(
      'photos.example.com is used by something else. Choose another name.',
    )
  })
  it('of a copy: what would go', () => {
    const job = { ...JOB, over: true, copy: ['films.example.com'] }
    const text = shown({ ...PAGE, signIn: IN, job })
    expect(text).toContain('films.example.com')
    expect(text).toContain('Nothing was changed yet.')
  })
  it('beside an open address: that it can be read, and why it does not answer', () => {
    const text = shown(open({ problem: 'Mac mini cannot be reached now.' }))
    expect(text).toContain(PAGE.inClear)
    expect(text).toContain('Mac mini cannot be reached now.')
    expect(text).toContain('Close it now')
  })
})

describe('the key', () => {
  const KEY = 'a-made-up-key-for-a-test'
  const html = (its = PHOTOS) =>
    renderToStaticMarkup(<Phones its={its} address={ADDRESS.address} page={PAGE} value={KEY} />)
  it('can be copied and is nowhere in the page', () => {
    expect(html()).not.toContain(KEY)
    expect(html()).toContain('aria-label="Copy key"')
  })
  it.each(SAYING)('stands with the other two values that the app %s asks', (app) => {
    const text = words(html({ ...PHOTOS, app }))
    for (const said of ['X-Door-Key', 'http://mac-mini.local:8501', 'https://photos.example.com'])
      expect(text).toContain(said)
  })
  it.each(SAYING)('says what to do where %s is not open at home', (app) => {
    expect(words(html({ ...PHOTOS, app, atHome: null }))).toContain('Also on my home network')
  })
  it('goes in a browser for an app that says nothing of phones', () => {
    const text = words(html())
    expect(text).toContain('In a browser')
    expect(text).not.toContain('On your phone')
  })
  it.each(SAYING)('has a value for each word of %s', (app) => {
    const has = { header: 'h', key: 'k', home: 'i', away: 'a' }
    expect(internetOf(app).before).not.toEqual([])
    for (const { values } of internetOf(app).phone)
      for (const v of values)
        expect(filled(v.value, has)).not.toBe(/^\{/.test(v.value) ? v.value : '')
  })
})

it('offers a name that Cloudflare can have', () => {
  expect(labelOf('Photos')).toBe('photos')
  expect(labelOf('  Café & Co. ')).toBe('cafe-co')
})
