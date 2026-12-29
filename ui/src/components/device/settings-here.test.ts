import { expect, it } from 'vitest'
import type { LinkStatus } from '../../host/controller/generated'
import type { NodeRow } from '../../lib/repo/nodes'
import { goes } from './settings-here'

const said = (l: Partial<LinkStatus>, n: Partial<NodeRow>, here: boolean) =>
  goes(l as LinkStatus, n as NodeRow, here).map(({ v, sub }) => [v, sub])

it('says how the line goes now, and why it is down', () => {
  const up = { connected: true, way: 'relay' as const }
  const relay = 'Through the relay, which cannot read it'
  expect(said(up, {}, true)[0]?.[0]).toBe(relay)
  expect(said(up, { connected: true }, false)[0]?.[0]).toBe(relay)
  // Away, what it last said of its line is no longer so.
  expect(said(up, { connected: false }, false)).toEqual([])
  expect(said(up, { connected: false, away: 'left' }, false)).toEqual([
    ['Not connected', 'It hung up.'],
  ])
  expect(said(up, { connected: null }, false)).toEqual([])
  const calls = { connected: false, state: 'connecting' as const }
  expect(said(calls, {}, true)).toEqual([['Calling your home', undefined]])
  expect(said({ ...calls, away: 'slept' }, {}, true)).toEqual([
    ['Calling your home', 'This computer slept.'],
  ])
})
