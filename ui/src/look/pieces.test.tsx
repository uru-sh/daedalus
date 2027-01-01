import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { BasePicture, ComputerPicture, Icon, kindOf, type PieceKind, PiecePicture } from './dots'

const PIECES: Record<PieceKind, true> = {
  board: true,
  case: true,
  cooler: true,
  cpu: true,
  disk: true,
  'disk-chip': true,
  gpu: true,
  memory: true,
  'memory-chip': true,
  network: true,
  psu: true,
  router: true,
  stick: true,
}
const boxOf = (el: React.ReactElement) =>
  /viewBox="([^"]*)".*<path d="M/.exec(renderToStaticMarkup(el))?.[1]

it('has a drawing for every part of a computer, and for what an app is built on', () => {
  for (const kind of Object.keys(PIECES) as PieceKind[])
    expect(boxOf(<PiecePicture kind={kind} />), kind).toBe('0 0 32 32')
  expect(boxOf(<BasePicture />)).toBe('0 0 32 32')
})

it('draws a watch as a watch, large and in a list', () => {
  expect(kindOf('watchos')).toBe('watch')
  expect(boxOf(<ComputerPicture kind={kindOf('watchos')} />)).toBe('0 0 32 32')
  expect(boxOf(<Icon name="watch" />)).toBe('0 0 20 20')
})
