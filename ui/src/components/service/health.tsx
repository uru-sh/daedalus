import type { ReactNode } from 'react'
import type { HealthDays, Place, Run, ServiceCopies } from '../../host/controller/generated'
import { bytes } from '../../lib/format'
import { LookHealth } from '../../look/service/health'
import { LookMadeOf } from '../../look/service/made-of'
import { fetchCopies, fetchHealth, fetchRuns } from '../../server/runs'
import { type Live, live } from '../live'

/** Everything that runs, and when each was copied: shared by all who ask. */
export const useRuns = live(fetchRuns, 30_000)
export const useCopies = live(fetchCopies, 300_000)

/** What a service is asked by: the name of its address, and its containers. */
export type Asked = { probe: string | null; containers: readonly string[] }

const READS = new Map<string, () => Live<HealthDays>>()
export function useHealth(a: Asked): Live<HealthDays> {
  const key = JSON.stringify([a.probe, a.containers])
  let use = READS.get(key)
  if (use === undefined) {
    const { probe, containers } = a
    use = live(() => {
      const end = new Date()
      end.setHours(24, 0, 0, 0)
      return fetchHealth({
        data: {
          probe,
          containers: [...containers],
          dayEnd: Math.floor(end.getTime() / 1000),
        },
      })
    }, 60_000)
    READS.set(key, use)
  }
  return use()
}

/**
 * How a service was: thirty days, its copies and restarts, a day of charts, and all it is made of.
 * Keyed by what it asks, so another service starts anew.
 */
export function Health({
  asked,
  runs,
  copies,
  children,
}: {
  asked: Asked
  /** Everything it is made of; null before it was read. */
  runs: readonly Run[] | null
  copies: ServiceCopies | null
  /** What only this service says of its health. */
  children?: ReactNode
}) {
  const h = useHealth(asked)
  return (
    <LookHealth
      asked={asked.probe !== null}
      health={h}
      charts={CHARTS}
      runs={runs}
      copies={copies}
      copyRows={(copies?.places ?? []).map((p) => ({
        key: `${p.what} ${p.dataset ?? ''} ${p.paths.join()}`,
        name: keeps(p, copies?.places ?? []),
        says: plain(p.says),
        title: whereOf(p),
      }))}
      says={plain}
    >
      {children}
    </LookHealth>
  )
}

/* ── a day of figures ─────────────────────────────────────────────────── */

const few = (n: number) =>
  n >= 10 || n === 0 ? n.toFixed(0) : n >= 1 ? n.toFixed(1) : n < 0.01 ? 'under 0.01' : n.toFixed(2)
const CHARTS = [
  { key: 'answers', title: 'Answers in', say: (n: number) => `${few(n)} ms` },
  { key: 'requests', title: 'Requests', say: (n: number) => `${few(n)} a minute` },
  { key: 'memory', title: 'Memory', say: (n: number) => bytes(n) },
  { key: 'cpu', title: 'Processor', say: (n: number) => `${few(n)}%` },
] as const

/* ── its copies, its parts ────────────────────────────────────────────── */

/** Where a copy is, by its path, is in the row's tip. */
const plain = (says: string) =>
  says
    .replace(/`/g, '')
    .replace(/ in [\w-]+\/\S+/, '')
    .replace(/\.$/, '')

const whereOf = (p: Place): string =>
  [...p.paths, p.dataset, p.mirror].filter((x) => x !== null).join('\n')

const KEEPS: Record<Place['what'], string> = {
  files: 'Its files',
  library: 'Its library',
  database: 'Its database',
  objects: 'Its uploads',
}

/** Two of a kind are told apart by their folder. */
const keeps = (p: Place, all: readonly Place[]) => {
  const folder = p.paths[0]?.split('/').at(-1)
  return folder === undefined || all.filter((x) => x.what === p.what).length < 2
    ? KEEPS[p.what]
    : `${KEEPS[p.what]}, ${folder}`
}

/** All it is made of: each container and each job, how it is, and its log. */
export function MadeOf({ runs }: { runs: readonly Run[] | null }) {
  return <LookMadeOf runs={runs} says={plain} />
}
