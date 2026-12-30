import { Link, type NavigateOptions } from '@tanstack/react-router'
import { BelongsFirst, NotHeard } from '../../components/device/belongs'
import { Details, type LineRow, OpenRow } from '../../components/device/kit'
import { nameOf } from '../../components/device/roles'
import { UpdateAll } from '../../components/device/update-all'
import { Wants } from '../../components/device/wants'
import { GuardedAwait } from '../../components/error'
import { PlaceHead } from '../../components/place-head'
import { useNow } from '../../components/poll'
import { useHere, useHost, useMemory, usePools } from '../../components/server/reads'
import { deviceTo, rootOf } from '../../components/shell/open'
import { useModules } from '../../components/tab-status'
import { useOwn } from '../../components/this-computer/own'
import { Button } from '../../components/ui/button'
import { accessoryOf, watchSays } from '../../lib/agent/accessory'
import { called } from '../../lib/agent/updates'
import { useLink } from '../../lib/client/link'
import { cn } from '../../lib/cn'
import type { MachinesData } from '../../lib/dashboard/machines'
import type { NodeSystemData } from '../../lib/dashboard/node-system'
import { pct } from '../../lib/format'
import { HERE } from '../../lib/places'
import type { NodeRow } from '../../lib/repo/nodes'
import { ComputerPicture, kindOf } from '../dots'
import { many } from '../facts'
import { Level } from '../graph'
import { amount } from '../home-computers'
import { All, LEADS, LINES, Open, Part, Unread } from '../part'
import { useTiles } from '../reads'
import { Facts, FactsComing, Quietly } from './bits'
import {
  at,
  type How,
  headline,
  howIs,
  kindFor,
  type Room,
  roomOf,
  type Shape,
  versionNote,
  whatIs,
} from './facts'
import { usePlacement, useReports } from './reads'

// Every computer with what is to be known at a glance, the phones, and who does what.

const LONG_SECS = 7 * 86_400

type Line = {
  id: string | null
  to: NavigateOptions
  name: string
  own: boolean
  shape: Shape
  server: boolean
  how: How
  /** Undefined while it is read, null where nobody knows. */
  room: Room | null | undefined
  apps: number
  models: number
  processor: number | null
  memory: Room | null
  version: string
  note: string | null
}

export function LookDevices({
  nodes,
  machines,
}: {
  nodes: readonly NodeRow[]
  machines: Promise<MachinesData>
}) {
  const mine = nodes.filter((n) => n.state === 'approved')
  return (
    <GuardedAwait
      resetKey="/computers"
      promise={machines.catch(() => null)}
      fallback={<Page mine={mine} d={undefined} />}
    >
      {(d) => <Page mine={mine} d={d} />}
    </GuardedAwait>
  )
}

/** `d` is undefined until it is read, and null when it could not be. */
function Page({ mine, d }: { mine: readonly NodeRow[]; d: MachinesData | null | undefined }) {
  const now = useNow(false) ?? Date.now()
  const computers = mine.filter((n) => !n.light)
  const phones = mine.filter((n) => n.light)
  const reports = useReports(computers.map((n) => n.id))
  const home = useHomeLine(d)
  const own = useOwn()?.id ?? null
  const lines = [home, ...computers.map((n) => lineFor(n, reports.get(n.id), d, own, now))]
  const wants = (d?.machines ?? []).filter((m) => m.pending !== null)
  return (
    <>
      <PlaceHead
        page="/computers"
        aside={
          <Button asChild variant={wants.length > 0 ? 'outline' : 'default'}>
            <Link to="/computers/manage">Add a computer</Link>
          </Button>
        }
      >
        {headline(lines)}
      </PlaceHead>
      <BelongsFirst who={d?.who ?? null} />
      {wants.map((m) => (
        <Wants key={m.pending?.id} m={m} />
      ))}
      <Table lines={lines} />
      <div className="mt-5 empty:hidden">
        <UpdateAll machines={d?.machines ?? []} />
      </div>
      <div className="mt-10 grid grid-cols-3 gap-x-12 gap-y-10 max-[77.5rem]:grid-cols-2 max-[77.5rem]:gap-x-10 max-rail:grid-cols-1 max-rail:gap-y-[30px]">
        <Phones phones={phones} own={own} now={now} d={d} />
        <Does />
        <Models />
      </div>
      <div className="mt-10 empty:hidden">
        <NotHeard who={d?.who ?? null} />
        <Quiet nodes={mine} now={now} />
      </div>
    </>
  )
}

/** A build has its name from whichever computer knows it. */
const namesOf = (d: MachinesData | null | undefined) => (d?.machines ?? []).map((m) => m.status)

/** The one that keeps the home says how it is by its own reads. */
function useHomeLine(d: MachinesData | null | undefined): Line {
  const said = namesOf(d)
  const modules = useModules()
  const { at: where } = useLink()
  const { value: host } = useHost()
  const { value: memory } = useMemory()
  const pools = usePools()
  const { value: here } = useHere()
  const { tiles } = useTiles(modules)
  const total = pools.value?.pools.reduce((n, p) => n + p.sizeBytes, 0) ?? 0
  const used = pools.value?.pools.reduce((n, p) => n + p.allocBytes, 0) ?? 0
  const how = howIs(
    { connected: where !== 'away', away: 'no-answer', lastSeenAt: '', light: false },
    host?.uptimeSeconds ?? null,
    0,
  )
  return {
    id: null,
    to: rootOf(HERE, modules).to,
    name: HERE.label,
    own: false,
    shape: { os: here?.os ?? 'linux', name: HERE.label },
    server: true,
    how: how.on ? how : { ...how, says: how.word },
    room: total > 0 ? { used, total } : pools.value === null && !pools.failed ? undefined : null,
    apps: tiles?.filter((t) => t.href !== null).length ?? 0,
    models: 0,
    processor: host?.cpuPct ?? null,
    memory:
      memory?.used == null || memory.total === null
        ? null
        : { used: memory.used, total: memory.total },
    version: here === null ? '' : called(here.version, ...said),
    note: null,
  }
}

function lineFor(
  n: NodeRow,
  report: NodeSystemData | undefined,
  d: MachinesData | null | undefined,
  own: string | null,
  now: number,
): Line {
  const m = d?.machines.find((x) => x.node?.id === n.id)
  const s = m?.status ?? report?.status ?? null
  const t = report?.telemetry ?? null
  return {
    id: n.id,
    to: deviceTo(n.id),
    name: n.name,
    own: n.id === own,
    shape: {
      os: n.os,
      form: m?.shape?.form ?? t?.machine.form ?? null,
      model: m?.shape?.model ?? t?.machine.model ?? null,
      name: n.name,
    },
    server: false,
    how: howIs(n, s?.os_uptime_secs ?? null, now),
    room: report === undefined && d === undefined ? undefined : roomOf(t),
    apps: s?.containers?.apps.length ?? 0,
    models: (report?.providers ?? []).reduce(
      (sum, p) => sum + (p.models ?? []).filter((x) => x.downloaded).length,
      0,
    ),
    processor: t?.cpu.usage_pct ?? null,
    memory:
      t?.memory.used_bytes == null || t.memory.total_bytes === null
        ? null
        : { used: t.memory.used_bytes, total: t.memory.total_bytes },
    version: called(s?.version ?? n.agentVersion, s, ...namesOf(d)),
    note: s === null ? null : versionNote(s),
  }
}

const COLUMNS =
  'grid grid-cols-[80px_minmax(0,1.5fr)_minmax(0,1.6fr)_minmax(0,.9fr)_minmax(0,.8fr)_minmax(0,1fr)_minmax(0,1fr)] gap-x-3.5 max-[77.5rem]:grid-cols-[80px_minmax(0,1.6fr)_minmax(0,1.4fr)_minmax(0,1fr)] max-rail:grid-cols-[68px_minmax(0,1fr)]'
/** Only where the window has the room; the version stands under the room used where it has not. */
const WIDE = 'max-[77.5rem]:hidden'

function Table({ lines }: { lines: readonly Line[] }) {
  return (
    <section data-place="computers#Yours" aria-label="Your computers">
      <div
        aria-hidden="true"
        className={cn(COLUMNS, 'h-[30px] text-muted-foreground text-note max-rail:hidden')}
      >
        <span className="col-start-2">Name</span>
        <span>Room used</span>
        <span>Apps</span>
        <span className={WIDE}>Processor</span>
        <span className={WIDE}>Memory</span>
        <span className={WIDE}>Version</span>
      </div>
      <ul className="m-0 list-none border-line border-b p-0 [&>li]:border-line [&>li]:border-t">
        {lines.map((c) => (
          <Computer key={c.id ?? 'home'} c={c} />
        ))}
      </ul>
    </section>
  )
}

function Computer({ c }: { c: Line }) {
  const { how, room, apps, models } = c
  return (
    <li
      data-place={`computers#${c.name}`}
      className={cn(
        COLUMNS,
        'relative min-h-[88px] items-center py-3 text-ui max-rail:items-start max-rail:py-[18px]',
      )}
    >
      <span className={cn(!how.on && 'opacity-60')}>
        <ComputerPicture kind={c.server ? 'server' : kindFor(c.shape)} size={2} />
      </span>
      <span className="flex min-w-0 flex-col text-muted-foreground text-note max-rail:text-ui">
        <Link
          {...c.to}
          data-row=""
          className={cn(
            LEADS,
            'line-clamp-2 font-medium text-ui [overflow-wrap:anywhere] after:absolute after:inset-0 hover:underline max-rail:text-section',
          )}
        >
          {c.name}
          {c.own && <span className="font-normal text-muted-foreground"> (this one)</span>}
        </Link>
        <span>
          {c.server ? `Home server, ${whatIs(c.shape).split(', ')[1] ?? ''}` : whatIs(c.shape)}
        </span>
        <span className={cn(how.bad && 'text-bad')}>{how.says}</span>
      </span>
      <span className="min-w-0 text-muted-foreground text-note max-rail:col-start-2 max-rail:mt-2.5 max-rail:text-ui rail:pr-8">
        {room === undefined ? (
          <>
            <Open w="100%" h={8} />
            <Open w={88} h={10} className="mt-2.5" />
          </>
        ) : room === null ? (
          <span>Not known</span>
        ) : (
          <>
            <Level full={room.used / room.total} off={!how.on} />
            <span className="mt-[7px] block">{amount(room)}</span>
          </>
        )}
        <span className="block min-[77.5625rem]:hidden">
          {c.version !== '' && `Version ${c.version}`}
          {c.note !== null && `. ${c.note}.`}
        </span>
      </span>
      <Two
        className="max-rail:hidden"
        first={apps > 0 ? many(apps, 'app', 'apps') : models > 0 ? modelsOf(models) : null}
        then={apps > 0 && models > 0 ? modelsOf(models) : null}
        quiet={!how.on}
      />
      <Two
        className={WIDE}
        first={!how.on ? how.word : c.processor === null ? null : pct(c.processor)}
        quiet={!how.on}
      />
      <Two className={WIDE} first={how.on && c.memory !== null ? amount(c.memory) : null} />
      <Two className={WIDE} first={c.version} then={c.note} />
    </li>
  )
}

const modelsOf = (n: number) => many(n, 'AI model', 'AI models')

const Two = ({
  first,
  then = null,
  quiet = false,
  className,
}: {
  first: string | null
  then?: string | null
  quiet?: boolean
  className?: string
}) => (
  <span className={cn('min-w-0', className)}>
    {first !== null && (
      <span className={cn('block', quiet && 'text-muted-foreground')}>{first}</span>
    )}
    {then !== null && <span className="block text-muted-foreground text-note">{then}</span>}
  </span>
)

function Phones({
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

function Does() {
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

function Models() {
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
function Quiet({ nodes, now }: { nodes: readonly NodeRow[]; now: number }) {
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
