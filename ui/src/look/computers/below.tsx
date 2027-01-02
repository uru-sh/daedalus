import { Link } from '@tanstack/react-router'
import { Details, type LineRow, OpenRow } from '../../components/device/kit'
import { nameOf } from '../../components/device/roles'
import { useHere } from '../../components/server/reads'
import { deviceTo } from '../../components/shell/open'
import { accessoryOf, watchSays } from '../../lib/agent/accessory'
import { called } from '../../lib/agent/updates'
import { cn } from '../../lib/cn'
import type { MachinesData } from '../../lib/dashboard/machines'
import { HERE } from '../../lib/places'
import type { NodeRow } from '../../lib/repo/nodes'
import { ComputerPicture, kindOf } from '../dots'
import { All, LEADS, LINES, Part, Unread } from '../part'
import { Facts, FactsComing, Quietly } from './bits'
import { at, howIs, kindFor } from './facts'
import { usePlacement } from './reads'

// Under the computers: the phones, who does what for the home, and those not heard for long.

const LONG_SECS = 7 * 86_400

/** A build has its name from whichever computer knows it. */
export const namesOf = (d: MachinesData | null | undefined) =>
  (d?.machines ?? []).map((m) => m.status)

export function Phones({
  phones,
  own,
  now,
  d,
}: {
  phones: readonly NodeRow[]
  own: string | null
  now: number
  d: MachinesData | null | undefined
}) {
  return (
    <Part
      title="Phones and tablets"
      place="computers#Phones and tablets"
      aside={<All to={{ to: '/computers/manage' }}>Add</All>}
    >
      {phones.length === 0 ? (
        <Quietly>None yet. Add yours to open your home from anywhere.</Quietly>
      ) : (
        <ul className={LINES}>
          {phones.map((n) => {
            const watch = accessoryOf(n)
            const said = watch === null ? null : watchSays(watch.facts)
            return (
              <li
                key={n.id}
                className="relative grid min-h-[52px] grid-cols-[32px_minmax(0,1fr)_auto] items-center gap-x-3.5 py-1.5 text-ui"
              >
                <ComputerPicture kind={kindOf(n.os)} />
                <span className="flex min-w-0 flex-col">
                  <Link
                    {...deviceTo(n.id)}
                    data-row=""
                    className={cn(
                      LEADS,
                      'truncate font-medium after:absolute after:inset-0 hover:underline',
                    )}
                  >
                    {n.name}
                    {n.id === own && (
                      <span className="font-normal text-muted-foreground"> (this one)</span>
                    )}
                  </Link>
                  <span className="text-muted-foreground text-note">
                    {howIs(n, null, now).says}
                  </span>
                  {watch !== null && (
                    <Link
                      {...deviceTo(watch.id)}
                      className="relative z-10 truncate text-muted-foreground text-note no-underline hover:text-foreground max-rail:py-2"
                    >
                      {watch.name}
                      {said !== null && `, ${said}`}
                    </Link>
                  )}
                </span>
                <span className="text-muted-foreground text-note">
                  {called(n.agentVersion, ...namesOf(d))}
                </span>
              </li>
            )
          })}
        </ul>
      )}
    </Part>
  )
}

export function Does() {
  const { value: placement, failed } = usePlacement()
  const { value: here } = useHere()
  const rows = (placement?.features ?? []).flatMap((f): LineRow[] => {
    const who =
      f.scope === 'box'
        ? f.enabled === true
          ? [HERE.label]
          : []
        : (placement?.machines ?? []).filter((m) => m.features[f.id]?.effective).map((m) => m.name)
    return who.length === 0 ? [] : [{ id: f.id, k: nameOf(f), v: who.join(', ') }]
  })
  const duties = [
    ['settings', 'Keeps your settings'],
    ['sign-in', 'Checks who you are'],
  ].flatMap(([duty, k]) =>
    here?.duties.some((x) => x === duty) === true ? [{ id: duty, k, v: HERE.label }] : [],
  ) as LineRow[]
  return (
    <Part
      title="What each one does"
      place="computers#What each does"
      aside={<All to={{ to: '/computers/roles' }}>Change</All>}
    >
      {placement === null && here === null ? (
        failed ? (
          <Unread again={() => void usePlacement.again()} />
        ) : (
          <FactsComing />
        )
      ) : (
        <Facts rows={[...duties, ...rows]} />
      )}
    </Part>
  )
}

export function Models() {
  const { value: placement, failed } = usePlacement()
  const aliases = placement?.aliases ?? []
  const names = new Map(placement?.machines.map((m) => [m.id, m]))
  return (
    <Part
      title="AI models"
      place="computers#AI models"
      aside={
        aliases.length > 0 && (
          <All to={{ to: '/computers/roles' }}>{`All ${String(aliases.length)}`}</All>
        )
      }
    >
      {placement === null ? (
        failed ? (
          <Unread again={() => void usePlacement.again()} />
        ) : (
          <FactsComing />
        )
      ) : aliases.length === 0 ? (
        <Quietly>None yet. A computer of yours can answer in place of the internet.</Quietly>
      ) : (
        <Facts
          rows={aliases.slice(0, 5).map((a) => {
            const first = a.computers[0]
            const m = first === undefined ? undefined : names.get(first.machine)
            return {
              id: a.alias,
              k: a.alias,
              v:
                m === undefined
                  ? 'Nobody'
                  : `${m.name}, ${m.connected ? (first?.not == null ? 'on' : 'not ready') : 'asleep'}`,
            }
          })}
        />
      )}
    </Part>
  )
}

/** Those that may never come back. */
export function Quiet({ nodes, now }: { nodes: readonly NodeRow[]; now: number }) {
  const quiet = nodes.filter((n) => n.lastSeenAgo > LONG_SECS && n.connected === false)
  if (quiet.length === 0) return null
  return (
    <Details title="Not heard for long" place="computers#Not heard for long" note="A week or more">
      <ul className="m-0 list-none p-0">
        {quiet.map((n) => (
          <OpenRow
            key={n.id}
            to={deviceTo(n.id, 'settings')}
            face={<ComputerPicture kind={kindFor({ os: n.os, name: n.name })} />}
            name={n.name}
            sub="If it is gone for good, end its access"
            side={at(Date.parse(n.lastSeenAt) / 1000, now)}
          />
        ))}
      </ul>
    </Details>
  )
}
