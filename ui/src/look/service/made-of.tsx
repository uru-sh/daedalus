import { Link } from '@tanstack/react-router'
import { useMemo } from 'react'
import { Ago } from '../../components/ago'
import type { Run } from '../../host/controller/generated'
import { cn } from '../../lib/cn'
import { LEADS, Open, Part } from '../part'

const WORD: Record<Run['state'], string> = {
  running: 'Running',
  working: 'Starting',
  done: 'Finished',
  idle: 'Waits',
  off: 'Stopped',
  restarting: 'Keeps stopping',
  failed: 'Failed',
}
const BAD: readonly Run['state'][] = ['off', 'restarting', 'failed']

/** All it is made of: each container and each job, how it is, and the way to what it wrote. */
export function LookMadeOf({
  runs,
  says,
}: {
  runs: readonly Run[] | null
  /** What a job is, without the paths in it. */
  says: (words: string) => string
}) {
  const sorted = useMemo(
    () =>
      [...(runs ?? [])].sort(
        (a, b) =>
          Number(a.container === null) - Number(b.container === null) || a.id.localeCompare(b.id),
      ),
    [runs],
  )
  if (runs !== null && runs.length === 0) return null
  return (
    <Part
      title="Its parts"
      place="service#its-parts"
      aside={runs === null ? undefined : 'Press one for its log'}
    >
      <ul className="m-0 mt-3 list-none p-0">
        {runs === null
          ? [150, 190, 130].map((w) => (
              <li key={w} className="flex h-[52px] items-center border-line border-t">
                <Open w={w} h={12} />
              </li>
            ))
          : sorted.map((r) => <One key={r.id} r={r} says={says} />)}
      </ul>
    </Part>
  )
}

function One({ r, says }: { r: Run; says: (words: string) => string }) {
  const at = r.changedAt ?? r.startedAt
  const inner = (
    <>
      <span className="min-w-0">
        <span className="block truncate font-mono text-[13px] decoration-2 decoration-gold underline-offset-4 group-hover/run:underline">
          {r.container ?? r.id.replace(/\.(service|timer)$/, '')}
        </span>
        {r.says !== '' && r.container === null && (
          <span className="block text-muted-foreground text-note [text-wrap:pretty]" title={r.says}>
            {says(r.says)}
          </span>
        )}
      </span>
      <span className="flex-none text-right text-muted-foreground text-ui">
        <span className={cn(BAD.includes(r.state) ? 'font-medium text-bad' : 'text-foreground')}>
          {WORD[r.state]}
        </span>
        {at !== null && (
          <span className="max-rail:block max-rail:text-note">
            <span className="max-rail:hidden">{r.state === 'running' ? ', started ' : ', '}</span>
            <Ago at={at * 1000} />
          </span>
        )}
      </span>
    </>
  )
  const row = 'flex min-h-[52px] items-center justify-between gap-4 py-2'
  return (
    <li className="border-line border-t">
      {r.logs === null ? (
        <span className={row}>{inner}</span>
      ) : (
        <Link to="/logs" search={r.logs} className={cn(LEADS, 'group/run', row)}>
          {inner}
        </Link>
      )}
    </li>
  )
}
