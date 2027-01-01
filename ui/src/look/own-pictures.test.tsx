import { renderToStaticMarkup } from 'react-dom/server'
import { afterEach, beforeEach, expect, it } from 'vitest'
import { keepPictures, ownPicture } from '../lib/own-pictures'
import { hasPicture, hasSmall } from './dots'
import './pictures'
import { AccountMark, Mark, pictureOf, whoseAt } from './mark'

const square = (size: number, ink = '#') => `${`${ink.repeat(size)}\n`.repeat(size)}`
const drawn = (el: React.ReactElement) => /<path d="([^"]*)"/.exec(renderToStaticMarkup(el))?.[1]
const solid = (size: number) =>
  Array.from(
    { length: size },
    (_, y) => `M0 ${String(y)}h${String(size)}v1h-${String(size)}z`,
  ).join('')

beforeEach(() =>
  keepPictures({
    ledger: { big: square(32), small: square(20) },
    // The same names as two of ours: one with a picture, one without.
    github: { big: square(32), small: square(20) },
    postgres: {},
    wrong: { big: square(20), small: 'words' },
  }),
)
afterEach(() => keepPictures(undefined))

it('draws the picture an app of the home brings, large and small', () => {
  expect(drawn(<Mark id="ledger" size={32} />)).toBe(solid(32))
  expect(drawn(<Mark id="ledger" size={24} whose="own" />)).toBe(solid(20))
  expect(ownPicture('wrong')).toEqual({})
  expect([hasPicture('wrong'), hasPicture('nobody')]).toEqual([false, false])
})

it('never gives an own app one of ours, nor an account one of the home', () => {
  // Its own, and its letter where it brings none.
  expect(drawn(<Mark id="github" size={32} whose="own" />)).toBe(solid(32))
  const letter = renderToStaticMarkup(<Mark id="postgres" size={32} />)
  expect(letter).toContain('>P<')
  // One the server said nothing of, by a name we drew, and by one that would be read as another's.
  for (const id of ['gmail', 'postgres-mcp'])
    expect(drawn(<Mark id={id} size={32} whose="own" />), id).toBeUndefined()
  // The account and the program keep ours.
  for (const mark of [
    <AccountMark key="a" id="github" size={20} />,
    <Mark key="b" id="github" size={20} whose="ours" />,
  ])
    expect(drawn(mark)).not.toBe(solid(20))
  expect([whoseAt('/icon-github.svg'), whoseAt('/icons/github')]).toEqual(['ours', undefined])
})

it('has a small one for every large one of ours', () => {
  keepPictures(undefined)
  for (const id of ['github', 'gmail', 'lemonade', 'postgres'])
    expect([hasPicture(id), hasSmall(id)], id).toEqual([true, true])
  // Each at its own size: the one is never taken for the other.
  const box = (size: number) =>
    /viewBox="([^"]*)"/.exec(renderToStaticMarkup(<Mark id="github" size={size} />))?.[1]
  expect([box(32), box(20)]).toEqual(['0 0 32 32', '0 0 20 20'])
  expect(pictureOf('postgres-mcp')).toBe('postgres')
})
