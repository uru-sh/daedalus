import { useEffect, useState } from 'react'
import { live } from '../../components/live'
import type { NodeSystemData } from '../../lib/dashboard/node-system'
import { fetchNodeSystemFn } from '../../server/machines'
import { fetchPlacement } from '../../server/placement'

/** What each computer does for the others, and who answers for a model. */
export const usePlacement = live(fetchPlacement, 60_000)

/** Each computer's own report, as it comes. One that does not is left out: its row stands without. */
export function useReports(ids: readonly string[]): ReadonlyMap<string, NodeSystemData> {
  const [reports, setReports] = useState<ReadonlyMap<string, NodeSystemData>>(new Map())
  const key = ids.join(' ')
  useEffect(() => {
    let on = true
    for (const id of key.split(' ').filter(Boolean))
      fetchNodeSystemFn({ data: { id } }).then(
        (d) => {
          if (on && d !== null) setReports((m) => new Map(m).set(id, d))
        },
        () => undefined,
      )
    return () => {
      on = false
    }
  }, [key])
  return reports
}
