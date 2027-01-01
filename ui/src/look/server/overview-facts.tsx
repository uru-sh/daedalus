import { useMemo } from 'react'
import { useNow } from '../../components/poll'
import {
  useBackups,
  useHere,
  useHost,
  useMemory,
  useNetwork,
  usePools,
  useRuns,
} from '../../components/server/reads'
import { page } from '../../components/server/to'
import { bytes, num, pct } from '../../lib/format'
import { timeOf, whenOf } from '../../lib/home'
import { homeComputer } from '../../lib/home-computer'
import { poolName } from '../../lib/pools'
import { FailedPart } from '../failed'
import { amount } from '../home-computers'
import { All, Part } from '../part'
import { type Known, Knowns, Why } from './bits'
import { alone, isMany, long } from './facts'

// The facts at the right of the home computer's first page.

const mbps = (n: number) => `${num(n, n < 10 ? 1 : 0)} Mbps`

export function Now() {
  const { value: host, failed } = useHost()
  const { value: memory, failed: noMemory } = useMemory()
  const { value: net, failed: noNet } = useNetwork()
  const { value: runs, failed: noRuns } = useRuns()
  const restart = runs?.runs.find((r) => /reboot/.test(r.id) && r.nextAt !== null)?.nextAt ?? null
  const hot = Math.max(0, ...(host?.temps.map((t) => t.value) ?? []))
  const far = net?.hops.filter((h) => h.rttMs !== null).at(-1)
  const rows: Known[] = [
    ...(host === null
      ? [{ k: 'Temperature', v: null }]
      : hot === 0
        ? []
        : [{ k: 'Temperature', v: `${hot.toFixed(0)} °C`, bad: hot >= 75 }]),
    ...(memory === null && !noMemory
      ? [{ k: 'Memory', v: null }]
      : memory?.used == null || memory.total === null
        ? []
        : [{ k: 'Memory', v: amount({ used: memory.used, total: memory.total }) }]),
    ...(host !== null && host.pressure.io === null
      ? []
      : [
          {
            id: 'io',
            k: (
              <Why says="How much of the last five minutes programs stood still until a disk answered. Near nothing is right.">
                Waiting for the disk
              </Why>
            ),
            v: host === null ? null : pct(host.pressure.io, 1),
          },
        ]),
    ...(net === null && !noNet
      ? [
          { k: 'Down', v: null },
          { k: 'Up', v: null },
        ]
      : []),
    ...(net?.wire.inMbps == null ? [] : [{ k: 'Down', v: mbps(net.wire.inMbps) }]),
    ...(net?.wire.outMbps == null ? [] : [{ k: 'Up', v: mbps(net.wire.outMbps) }]),
    ...(far?.rttMs == null ? [] : [{ k: 'Internet answers in', v: `${num(far.rttMs)} ms` }]),
    ...(host === null
      ? [{ k: 'On for', v: null }]
      : host.uptimeSeconds === null
        ? []
        : [{ k: 'On for', v: long(host.uptimeSeconds) }]),
    ...(runs === null
      ? noRuns
        ? []
        : [{ k: 'Restarts by itself', v: null }]
      : [{ k: 'Restarts by itself', v: restart === null ? 'Not planned' : timeOf(restart) }]),
  ]
  return (
    <Part
      title="Now"
      place="computers/home#Now"
      aside={<All to={page('system', 'host')}>Details</All>}
    >
      {host === null && failed ? (
        <FailedPart
          why="Its figures did not come. The rest of the page is right."
          again={() => void useHost.again()}
        />
      ) : (
        <Knowns rows={rows} />
      )}
    </Part>
  )
}

export function Copies() {
  const { value: d, failed } = useBackups()
  const pools = usePools().value
  const now = useNow(true)
  const left = useMemo(
    () => (d === null || pools === null ? null : alone(pools.pools, pools.datasets, d.pairs)),
    [d, pools],
  )
  if (d === null && !failed)
    return (
      <Part title="Copies" place="computers/home#Copies">
        <Knowns
          rows={[
            { k: 'Last copy', v: null },
            { k: 'To', v: null },
          ]}
        />
      </Part>
    )
  const ends = d?.pairs.map((p) => p.targetAt) ?? []
  const at = ends.length > 0 && ends.every((t) => t !== null) ? Math.min(...ends) : null
  const to = pools?.pools.find((p) => d?.pairs[0]?.target.startsWith(`${p.name}/`))
  return (
    <Part
      title="Copies"
      place="computers/home#Copies"
      aside={<All to={page('system', 'backups')}>All of them</All>}
    >
      {d === null ? (
        <FailedPart
          why="The copies were not read. The rest of the page is right."
          again={() => void useBackups.again()}
        />
      ) : (
        <>
          <Knowns
            rows={[
              {
                k: 'Last copy',
                v:
                  d.pairs.length === 0
                    ? 'Nothing is copied'
                    : at === null
                      ? 'Never made'
                      : whenOf(at, now ?? Date.now()),
                bad: at === null,
              },
              ...(to === undefined || pools === null
                ? []
                : [{ k: 'To', v: `Its ${poolName(to, pools.datasets).toLowerCase()}` }]),
            ]}
          />
          {left !== null && (
            <p className="m-0 border-line border-t py-[11px] text-note">
              <b className="font-medium">
                {left.name} {isMany(left.name) ? 'are' : 'is'} not copied.
              </b>{' '}
              <span className="text-muted-foreground">
                {bytes(left.bytes)}. If{' '}
                {left.mirrored ? 'both disks they are on fail' : 'the disk fails'},{' '}
                {isMany(left.name) ? 'they are' : 'it is'} gone.
              </span>
            </p>
          )}
        </>
      )}
    </Part>
  )
}

const DUTY = {
  settings: { k: 'Settings', v: 'Kept here' },
  'sign-in': { k: 'Sign-in', v: 'Checks who a person is' },
} as const

export function ForTheOthers() {
  const here = useHere().value
  const duties = (here?.duties ?? []).flatMap((d) => (d === 'unknown' ? [] : [DUTY[d]]))
  if (duties.length === 0) return null
  return (
    <Part
      title="What it does for the others"
      place="computers/home#Duties"
      aside={<All to={{ to: '/computers/roles' }}>Change</All>}
    >
      <Knowns rows={duties} />
      <span className="sr-only">{homeComputer()} does this for every computer of the home.</span>
    </Part>
  )
}
