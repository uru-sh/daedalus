import { called } from '../../../lib/agent/updates'
import type { MachinesData } from '../../../lib/dashboard/machines'
import { num } from '../../../lib/format'
import { Ago } from '../../ago'
import { Details, type LineRow, Lines, Nothing, Wrong } from '../kit'
import { State } from '../overview'
import { RotateKey, RotationState } from './rotate'
import { SessionHostRestart, sessionHostRow } from './session-host'

/** A run's target by its name. */
function nameOf(d: MachinesData, target: string): string {
  if (target === 'box') return 'your home'
  const m = d.machines.find((x) => (x.node?.id ?? x.pending?.id) === target)
  return m?.node?.name ?? m?.pending?.hostname ?? target
}

export function Unanswered({ d }: { d: MachinesData }) {
  if (d.unknownRuns.length === 0) return null
  return (
    <Details
      title="No answer came"
      place="computers/manage#No answer came"
      note="Look there, and ask again if it is needed"
    >
      <Lines
        rows={d.unknownRuns.map((r) => ({
          id: `${r.operation}${r.target}${r.since}`,
          k: r.operation,
          v: nameOf(d, r.target),
          sub: (
            <>
              Asked by {r.by}
              {r.since !== '' && (
                <>
                  , <Ago at={r.since} />
                </>
              )}
              . It may or may not have happened, and is never sent again by itself.
            </>
          ),
        }))}
      />
    </Details>
  )
}

/** Where devices knock, and the key they know the server by. */
export function Door({ d }: { d: MachinesData }) {
  const { controller: c, sync, sessionHost } = d
  if (!c.reachable)
    return (
      <Details title="Your home’s side" place="computers/manage#Your home’s side">
        <Wrong>It does not answer phones and computers now: {c.error}</Wrong>
        <Nothing>What is changed here reaches them when it does.</Nothing>
      </Details>
    )
  const rows: LineRow[] = [
    {
      k: 'Computers connect to',
      ...(c.address === null ? { v: 'Nothing listens' } : { code: c.address }),
    },
    { k: 'Its key', code: c.fingerprint },
    ...(c.rotation === null
      ? []
      : [{ k: 'Its key is changing', v: <RotationState r={c.rotation} /> }]),
    { k: 'Daedalus', v: called(c.version) },
    ...(sessionHost === null ? [] : [sessionHostRow(sessionHost)]),
    {
      k: 'Computers it lets in',
      v:
        sync === null ? (
          'Not told since it started'
        ) : sync.error !== null ? (
          <State dot="bad">Not told</State>
        ) : (
          <>
            {num(sync.sent.length)}, told <Ago at={sync.at} />
          </>
        ),
      ...(sync?.error != null
        ? { sub: sync.error }
        : (sync?.skipped.length ?? 0) > 0
          ? { sub: `${num(sync?.skipped.length ?? 0)} left out` }
          : {}),
    },
  ]
  return (
    <Details title="Your home’s side" place="computers/manage#Your home’s side">
      <Lines rows={rows} />
      <div className="flex flex-wrap items-start gap-2">
        <RotateKey rotating={c.rotation !== null} />
        {sessionHost !== null && <SessionHostRestart line={sessionHost} />}
      </div>
    </Details>
  )
}
