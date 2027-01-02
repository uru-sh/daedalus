import { describe, expect, it } from 'vitest'
import type { PlacedApp } from '../../host/controller/generated'
import { moving, nowhere, says, saysThere } from './says'

const at = (more: Partial<PlacedApp>): PlacedApp => ({
  app: 'memos',
  name: 'Memos',
  computer: 'c1',
  computerName: 'studio',
  gone: false,
  reached: true,
  is: 'runs',
  data: true,
  othersWait: false,
  deleting: false,
  sent: true,
  next: null,
  why: null,
  entered: [],
  answers: {},
  disks: {},
  mark: '',
  ...more,
})

describe('how an app on another computer stands', () => {
  it('waits for a computer that is away, and says when it goes on', () => {
    expect(says(at({ is: 'coming', reached: false }))).toEqual({
      dot: 'run',
      words: 'Waits for studio',
      sub: 'It starts when studio is back.',
    })
    expect(says(at({ is: 'leaving', deleting: true, reached: false }))).toEqual({
      dot: 'run',
      words: 'Being deleted from studio',
      sub: 'It goes when studio is back.',
    })
  })
  it('says what its computer does now', () => {
    expect(says(at({ is: 'coming' })).words).toBe('Asking studio')
    expect(says(at({ is: 'coming', next: 'Downloading' }))).toEqual({
      dot: 'run',
      words: 'Starting on studio',
      sub: 'Downloading',
    })
  })
  it('waits for the internet of a computer, which refused nothing', () => {
    const said = 'It could not be downloaded from ghcr.io: it does not answer now.'
    const p = at({ is: 'coming', data: false, why: { word: 'no_internet', says: said } })
    expect(says(p)).toEqual({
      dot: 'run',
      words: 'Waits to start on studio',
      sub: `${said} It tries again by itself.`,
    })
    expect(moving(p)).toBe(true)
    expect(nowhere(p)).toBe(false)
  })
  it('gives the reason the computer gave', () => {
    const why = { word: 'failed', says: 'studio has 1 GB of free memory.' } as const
    const p = at({ is: 'stuck', data: false, why })
    expect(says(p).sub).toBe('studio has 1 GB of free memory. Nothing of it is there.')
    expect(nowhere(p)).toBe(true)
    // With its data there, it goes to no other computer.
    const kept = at({ is: 'stuck', why })
    expect(says(kept).sub).toBe('studio has 1 GB of free memory. Its data is still on studio.')
    expect(nowhere(kept)).toBe(false)
  })
  it('says where the data is once it is off, or its computer has left', () => {
    expect(says(at({ is: 'off' })).sub).toBe('Its data is still on studio.')
    const gone = at({ is: 'coming', gone: true })
    expect(says(gone).words).toBe('studio is no longer one of your computers')
    expect(moving(gone)).toBe(false)
  })
})

it('leaves out the computer where it is named beside the words', () => {
  expect(saysThere(at({ is: 'stuck' }))).toBe('It did not start')
  expect(saysThere(at({ is: 'leaving', deleting: true }))).toBe('Being deleted')
  expect(saysThere(at({ is: 'off' }))).toBe('Off')
})
