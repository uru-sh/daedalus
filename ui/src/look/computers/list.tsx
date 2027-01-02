import { Link, type NavigateOptions } from '@tanstack/react-router'
import { BelongsFirst, NotHeard } from '../../components/device/belongs'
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
import { called } from '../../lib/agent/updates'
import { useLink } from '../../lib/client/link'
import { cn } from '../../lib/cn'
import type { MachinesData } from '../../lib/dashboard/machines'
import type { NodeSystemData } from '../../lib/dashboard/node-system'
import { pct } from '../../lib/format'
import { HERE } from '../../lib/places'
import type { NodeRow } from '../../lib/repo/nodes'
import { ComputerPicture } from '../dots'
import { many } from '../facts'
import { Level } from '../graph'
import { amount } from '../home-computers'
import { LEADS, Open } from '../part'
import { useApps } from '../reads'
import { Does, Models, namesOf, Phones, Quiet } from './below'
import {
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
import { useReports } from './reads'

// Every computer with what is to be known at a glance, the phones, and who does what.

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

/** The one that keeps the home says how it is by its own reads. */
function useHomeLine(d: MachinesData | null | undefined): Line {
  const said = namesOf(d)
  const modules = useModules()
  const { at: where } = useLink()
  const { value: host } = useHost()
  const { value: memory } = useMemory()
  const pools = usePools()
  const { value: here } = useHere()
  const listed = useApps(modules)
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
    apps: listed?.filter((a) => a.on === null && a.is === 'runs').length ?? 0,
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
      <ul className="m-0 list-none border-line border-b p-0 [&>li]:border-line [&>li]:border-t max-rail:[&>li:first-child]:border-t-0">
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
      <ComputerPicture kind={c.server ? 'server' : kindFor(c.shape)} size={2} />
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
          {c.server ? `Home computer, ${whatIs(c.shape).split(', ')[1] ?? ''}` : whatIs(c.shape)}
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
        first={apps > 0 ? appsOf(apps) : models > 0 ? modelsOf(models) : null}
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
const appsOf = (n: number) => (n === 1 ? '1 app' : `${n} apps`)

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
