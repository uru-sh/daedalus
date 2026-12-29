import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import type { Notes } from '../host/controller/generated'
import { countOf, WhatsNew } from './whats-new'

const notes: Notes = {
  before: ['The folder of the photos moves.'],
  new: ['Faster search.', 'Albums can be shared.'],
  of: 41,
  all: 'https://example.org/notes',
}
const drawn = (n: Notes) => renderToStaticMarkup(<WhatsNew notes={n} />)

describe('what is new', () => {
  it('says first what to know before the update, and all of it', () => {
    const before = ['One.', 'Two.', 'Three.', 'Four.', 'Five.', 'Six.']
    const html = drawn({ ...notes, before })
    for (const line of before) expect(html).toContain(line)
    expect(html.indexOf('Six.')).toBeLessThan(html.indexOf('Faster search.'))
  })
  it('says how many there are only when some are not here', () => {
    expect(countOf(notes)).toBe('2 of 41 changes')
    expect(countOf({ ...notes, of: 2 })).toBeNull()
  })
  it('opens a page of the web and nothing else', () => {
    expect(drawn(notes)).toContain('href="https://example.org/notes"')
    expect(drawn({ ...notes, all: 'javascript:alert(1)' })).not.toContain('href')
    expect(drawn({ before: [], new: [], of: 0, all: '' })).toBe('')
  })
})
