import { existsSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import type { AppLibrary, AppsDisk } from '../../host/controller/generated'
import { SecondFolders } from './beside'
import { ItsFiles } from './its-files'
import { LeftBehind } from './left'
import { WhereFilesGo } from './pick'
import { AppsRoom, hasRoom } from './room'
import { asksWhere, disksSent, pickedOf, staysWhere } from './words'

vi.mock('@tanstack/react-router', async (all) => ({
  ...(await all<typeof import('@tanstack/react-router')>()),
  useRouter: () => null,
}))
vi.mock('../in-browser', () => ({ HAS_SESSION: true, InBrowser: () => null }))

// What the computers really say: the agent's own tests hold these samples to its types.
type Sample = { disks: AppsDisk[] | null; libraries: AppLibrary[] }
const FILE = 'agent/src/service/web/fixtures/where-files-go.json'
const here = fileURLToPath(new URL(`../../../../${FILE}`, import.meta.url))
const samples = JSON.parse(readFileSync(existsSync(here) ? here : `/engine/${FILE}`, 'utf8'))
const of = (name: string): Sample => {
  if (!(name in samples)) throw new Error(`no sample: ${name}`)
  return samples[name]
}
const PHOTOS = ['library']
const two = of('two disks beside its own, one of them no use')
const PICTURES = '0b1c2d3e-0000-4000-8000-000000000001'

const plain = (html: string) => html.replace(/<[^>]+>/g, ' ').replace(/&#x27;/g, "'")
const question = (s: Sample, brings = PHOTOS) =>
  renderToStaticMarkup(
    <WhereFilesGo
      brings={brings}
      disks={s.disks}
      libraries={s.libraries}
      picked={null}
      onPick={() => {}}
    />,
  )

describe('where the files go', () => {
  it('is asked only where there is something to choose', () => {
    expect(question(of('a Mac'))).toBe('')
    expect(question({ ...of('a Mac'), libraries: [] })).toBe('')
    expect(question(of('an older one, which does not say its disks'))).toBe('')
    expect(question(two, [])).toBe('')
    expect(question(two)).toContain('Where the files go')
  })
  it('is not asked again of what is there already', () => {
    const there = { ...two, libraries: of('a Mac').libraries }
    expect(question(there)).toBe('')
    expect(disksSent(PHOTOS, there.disks, there.libraries, PICTURES)).toEqual({})
    // A folder that is new in this version of the app still has a choice.
    expect(disksSent(['library', 'films'], there.disks, there.libraries, PICTURES)).toEqual({
      disks: { films: PICTURES },
    })
  })
  it('shows each disk with its room, and one that is no use with its reason', () => {
    const html = question(two)
    for (const d of two.disks ?? []) expect(plain(html)).toContain(d.name)
    expect(plain(html)).toContain('3.0 TB free')
    expect(plain(html)).toContain('formatted as exfat')
    expect(html.match(/<input[^>]*disabled/g)).toHaveLength(1)
  })
  it('sends one answer for every folder, the own disk as null', () => {
    const sent = (p: string | null) => disksSent(['films', 'series'], two.disks, [], p)
    expect(sent(PICTURES)).toEqual({ disks: { films: PICTURES, series: PICTURES } })
    expect(sent(null)).toEqual({ disks: { films: null, series: null } })
    expect(disksSent(PHOTOS, null, [], null)).toEqual({})
    expect(asksWhere(PHOTOS, two.disks, [])).toBe(true)
  })
  it('begins with what was said last, if that can still be', () => {
    expect(pickedOf(two.disks, { library: PICTURES })).toBe(PICTURES)
    expect(pickedOf(two.disks, { library: '1A2B-3C4D' })).toBe(null)
    expect(pickedOf(two.disks, { library: 'gone' })).toBe(null)
    expect(pickedOf(two.disks)).toBe(null)
  })
})

describe('where its files are', () => {
  const said = (name: string, on?: string) =>
    plain(
      renderToStaticMarkup(
        <ItsFiles libraries={of(name).libraries} {...(on === undefined ? {} : { on })} />,
      ),
    )
  it('says the place and the room', () => {
    expect(said('a Mac')).toContain("on this Mac, in Daedalus's own room, with 300 GB left.")
    expect(said('a Mac', 'Ana’s Mac')).toContain("are on Ana’s Mac, in Daedalus's own room")
  })
  it('says what the computer says once it is nearly full', () => {
    expect(said('nearly full')).toContain('Photos has 14 GB left on this disk.')
    expect(said('its last room')).toContain('Photos has 1 GB left on this disk.')
  })
  it('says plainly that the disk is away, and what becomes of the app', () => {
    const html = said('its disk is away')
    expect(html).toContain('that disk is not connected')
    expect(html).toContain('Photos waits for it, and starts by itself')
    expect(html).toContain('Nothing was deleted')
  })
  it('says what stays before an app is deleted', () => {
    expect(staysWhere('Photos', of('a Mac').libraries, 'Attic')).toBe(
      "What you brought to Photos stays, on Attic, in Daedalus's own room.",
    )
    expect(staysWhere('Notes', [])).toBe(null)
  })
})

describe('the room of each disk', () => {
  const room = (s: Sample) =>
    plain(renderToStaticMarkup(<AppsRoom disks={s.disks ?? []} libraries={s.libraries} />))
  it('names whose files are there, and a disk that is away', () => {
    expect(room(of('a Mac'))).toContain('The files of Photos are here.')
    expect(room(two)).toContain('formatted as exfat')
    expect(
      plain(renderToStaticMarkup(<AppsRoom disks={two.disks ?? []} libraries={[]} on="Den" />)),
    ).toContain('Its own disk')
    expect(room(two)).not.toContain('Its own disk')
    expect(room(of('its last room'))).toContain('Nearly full. The files')
    expect(room(of('its disk is away'))).toContain('Not connected')
  })
  it('is left out where nothing is to say', () => {
    expect(hasRoom(null, [])).toBe(false)
    expect(hasRoom(of('a Mac').disks, [])).toBe(false)
    expect(hasRoom(of('a Mac').disks, of('a Mac').libraries)).toBe(true)
    expect(hasRoom(of('nearly full').disks, [])).toBe(true)
  })
})

describe('what apps that are gone left', () => {
  const [left] = of('deleted, and its library stayed').libraries
  const list = (more: Partial<AppLibrary>) =>
    renderToStaticMarkup(
      <LeftBehind
        libraries={[{ ...(left as AppLibrary), ...more }]}
        computer="k1"
        path="/"
        onAsked={() => {}}
      />,
    )
  it('is there with its size, its place and one way to delete it', () => {
    const html = list({})
    expect(plain(html)).toMatch(/45 GB, in \S+\/photos\/library\./)
    expect(html.match(/<button/g)).toHaveLength(1)
    expect(list({ left: false })).not.toContain('Photos')
  })
  it('has no button where it cannot go, and says why', () => {
    for (const [more, why] of [
      [{ yours: true }, 'Somebody chose this folder'],
      [{ away: true }, 'Its disk is not connected'],
      [{ going: true }, 'It is being deleted'],
    ] as const) {
      expect(plain(list(more))).toContain(why)
      expect(list(more)).not.toContain('<button')
    }
  })
  it('says why it did not go, and can be asked again', () => {
    const html = list({ stays: 'Not all of it was deleted. It is still there.' })
    expect(plain(html)).toContain('Not all of it was deleted.')
    expect(html).toContain('<button')
  })
})

describe('a second folder of an app', () => {
  const wiki = { app: 'wiki', at: 1_798_500_000, size: 180 * 1024 ** 2 }
  const said = (beside: (typeof wiki)[], on?: string) =>
    plain(
      renderToStaticMarkup(
        <SecondFolders
          beside={beside}
          names={[{ id: 'wiki', name: 'Wiki' }]}
          {...(on === undefined ? {} : { on })}
        />,
      ),
    )
  it('has its day, its size and the way to change to it', () => {
    const html = said([wiki], 'Ana’s Mac')
    expect(html).toMatch(/180 MB, last changed on\s+\d+ December 2026/)
    expect(html).toContain('To open Wiki with it, run this in Terminal on Ana’s Mac.')
    expect(html.replace(/\s/g, '')).toContain('daedalus-agentcontainersotherwiki')
  })
  it('says which one comes where there are several', () => {
    const html = said([wiki, { ...wiki, at: wiki.at + 86_400, size: 5 * 1024 ** 2 }])
    expect(html).toMatch(/5\.0 MB.*180 MB/s)
    expect(html).toContain('with the newest of these')
  })
})
