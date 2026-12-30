import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import type { Question } from '../../host/controller/generated'
import { againOf } from './asks'
import { Questions } from './questions'

const find: Question = {
  id: 'find',
  label: 'Find people',
  yes: false,
  memory: 2048,
  download: 700,
  why: 'Pictures needs 3 GB of free memory.',
}

describe('the questions of an app', () => {
  it('ties why a yes is not possible to its switch', () => {
    const html = renderToStaticMarkup(<Questions all={[find]} said={{}} onSay={() => undefined} />)
    const id = /aria-describedby="([^"]+)"/.exec(html)?.[1]
    expect(id).toBeDefined()
    expect(html).toMatch(new RegExp(`<p id="${id}"[^>]*>Pictures needs 3 GB`))
    const fits = { ...find, why: null }
    const plain = renderToStaticMarkup(<Questions all={[fits]} said={{}} onSay={() => undefined} />)
    expect(plain).not.toContain('aria-describedby')
  })
  it('says when another answer brings another version too', () => {
    expect(againOf(true)).toContain('in the other version')
    expect(againOf(false)).not.toContain('version')
  })
})
