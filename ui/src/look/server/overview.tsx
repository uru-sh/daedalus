import { Link } from '@tanstack/react-router'
import { useNow } from '../../components/poll'
import { MadeOf } from '../../components/server/made-of'
import { useBroke, useDisks, useHost, usePools } from '../../components/server/reads'
import { page } from '../../components/server/to'
import { useModules } from '../../components/tab-status'
import { Button } from '../../components/ui/button'
import { Parts } from '../../components/viz'
import { cn } from '../../lib/cn'
import { bytes, num, pct } from '../../lib/format'
import { ownerTo, timeOf, whenOf } from '../../lib/home'
import { allPages } from '../../lib/places'
import { FULL, poolName } from '../../lib/pools'
import { useRestart } from '../../modules/system/view/use-restart'
import { OwnerPicture } from '../face'
import { FailedPart } from '../failed'
import { Graph, Level } from '../graph'
import { amount } from '../home-computers'
import { All, LINES, Open, Part } from '../part'
import { useTiles, useVerdict } from '../reads'
import { BIG, LEFT, RIGHT, SIDES } from './bits'
import { fills, usual } from './facts'
import { HomeHead } from './head'
import { Copies, ForTheOthers, Now } from './overview-facts'
import { GoesOn } from './overview-goes'
import { RestartButton, RestartSays } from './restart'

// The home computer's first page: how busy it is, what fills it and what it runs at the left, its
// facts at the right.

export function LookOverview() {
  const restart = useRestart()
  const host = useHost().value
  return (
    <HomeHead
      state={<HowItIs />}
      coming={<Coming />}
      aside={
        <>
          <Button asChild variant="outline">
            <Link to="/logs">Logs</Link>
          </Button>
          <RestartButton
            of={restart}
            containers={host?.containers.total ?? null}
            uptimeSeconds={host?.uptimeSeconds ?? null}
          />
        </>
      }
    >
      <RestartSays of={restart} />
      <div className={SIDES}>
        <div className={LEFT}>
          <Processor />
          <Filled />
          <Disks />
          <AppsOnIt />
          <GoesOn />
        </div>
        <div className={RIGHT}>
          <Now />
          <Copies />
          <ForTheOthers />
        </div>
      </div>
      <MadeOf of="server" />
    </HomeHead>
  )
}

function HowItIs() {
  const { value, failed } = useVerdict()
  if (value === null)
    return failed ? (
      'Home computer. How it is could not be read now.'
    ) : (
      <Open w={216} h={12} className="my-[5px]" />
    )
  const { status, says } = value.home
  const fine = status !== 'down' && status !== 'attention'
  return (
    <>
      Home computer, Linux.{' '}
      <span className={fine ? '' : 'font-medium text-bad'}>
        {fine ? 'All is well.' : `${says.replace(/\.$/, '')}.`}
      </span>
    </>
  )
}

/** Its own shape in open dots. */
function Coming() {
  return (
    <div aria-hidden="true" className={SIDES}>
      <div className={LEFT}>
        {[120, 16, 88].map((h) => (
          <div key={h}>
            <Open w={96} h={12} className="my-1" />
            <Open w="100%" h={h} className="mt-4" />
          </div>
        ))}
      </div>
      <div className={RIGHT}>
        {[7, 3].map((n) => (
          <div key={n}>
            <Open w={72} h={12} className="my-1" />
            <Open w="100%" h={n * 40} className="mt-4" />
          </div>
        ))}
      </div>
    </div>
  )
}

const HOURS = 6

function Processor() {
  const { value: host, failed } = useHost()
  const { value: broke, failed: unread } = useBroke()
  const now = (useNow(true) ?? Date.now()) / 1000
  const day = broke?.machine?.cpu ?? []
  const line = day.slice(-Math.max(2, Math.round((day.length * HOURS) / 24)))
  const top = line.reduce<number>((m, v, i) => (v !== null && v > (line[m] ?? -1) ? i : m), 0)
  const at = now - HOURS * 3600 * (1 - top / Math.max(1, line.length - 1))
  const high = line[top]
  const range = usual(line)
  if ((host === null && failed) || (broke === null && unread))
    return (
      <Part title="Processor" place="computers/home#Processor">
        <FailedPart
          why="Its figures did not come. The rest of the page is right."
          again={() => {
            void useHost.again()
            void useBroke.again()
          }}
        />
      </Part>
    )
  return (
    <Part
      title="Processor"
      place="computers/home#Processor"
      aside={<All to={page('system', 'host')}>Last 6 hours</All>}
    >
      <div className="mt-2.5 mb-3 flex flex-wrap items-baseline justify-between gap-x-6">
        <span className="text-muted-foreground text-ui">
          {host === null ? (
            <Open w={64} h={24} className="my-1.5" />
          ) : (
            <b className={cn(BIG, 'mr-1 text-foreground')}>{pct(host.cpuPct)}</b>
          )}
          {host?.cores != null && `of ${num(host.cores)} threads`}
        </span>
        {high != null && (
          <span className="text-muted-foreground text-note">
            {range !== null && `Usually ${String(range[0])} to ${String(range[1])}%. `}
            {`Highest ${timeOf(at)}, ${high.toFixed(0)}%.`}
          </span>
        )}
      </div>
      {line.some((v) => v !== null) ? (
        <>
          <Graph
            values={line}
            rows={60}
            label={`The processor in the last ${String(HOURS)} hours, highest ${(high ?? 0).toFixed(0)}%`}
          />
          <p
            aria-hidden="true"
            className="m-0 mt-1.5 flex justify-between text-axis text-muted-foreground"
          >
            {[0, 1, 2, 3, 4].map((i) => (
              <span key={i}>{timeOf(now - HOURS * 3600 * (1 - i / 4))}</span>
            ))}
          </p>
        </>
      ) : (
        <p className="m-0 border-line border-t pt-3 text-muted-foreground text-ui">
          Its last hours are not kept yet.
        </p>
      )}
    </Part>
  )
}

function Filled() {
  const { value: d, failed } = usePools()
  if (d === null) {
    if (!failed)
      return (
        <Part title="What fills it" place="computers/home#What fills it">
          <Open w="100%" h={16} className="mt-4" />
          <Open w={360} h={12} className="mt-3.5" />
        </Part>
      )
    return (
      <Part title="What fills it" place="computers/home#What fills it">
        <FailedPart
          why="The disks were not read. The rest of the page is right."
          again={() => void usePools.again()}
        />
      </Part>
    )
  }
  const total = d.pools.reduce((n, p) => n + p.sizeBytes, 0)
  const used = d.pools.reduce((n, p) => n + p.allocBytes, 0)
  const free = d.pools.reduce((n, p) => n + p.freeBytes, 0)
  return (
    <Part
      title="What fills it"
      place="computers/home#What fills it"
      aside={<All to={page('system', 'pools')}>{amount({ used, total })}</All>}
    >
      <div className="mt-4">
        <Parts
          parts={fills(d.pools, d.datasets).map((x) => ({
            label: x.name,
            value: x.bytes,
            display: bytes(x.bytes),
          }))}
          total={total}
          rest={{ label: 'Free', display: bytes(free) }}
        />
      </div>
    </Part>
  )
}

function Disks() {
  const { value: pools, failed } = usePools()
  const read = useDisks().value
  const now = useNow(true)
  if (pools === null)
    return failed ? null : (
      <Part title="Disks" place="computers/home#Disks">
        <Open w="100%" h={176} className="mt-3" />
      </Part>
    )
  const disks = read?.disks ?? []
  const bad = disks.filter((d) => d.passed === false)
  const last = disks.flatMap((d) => {
    const t = d.selfTests[0]
    return t?.hours == null || d.powerOnHours === null ? [] : [d.powerOnHours - t.hours]
  })
  const n = disks.length
  return (
    <Part
      title="Disks"
      place="computers/home#Disks"
      aside={<All to={page('system', 'disks')}>Details</All>}
    >
      <ul className={LINES}>
        {pools.pools.map((p) => {
          const wrong = p.health !== 'ONLINE'
          const full = p.capacityPct > FULL
          return (
            <li key={p.name} className={DISK}>
              <span className="min-w-0 [overflow-wrap:anywhere]">
                {poolName(p, pools.datasets)}
                {p.vdevs.some((v) => v.name.startsWith('mirror')) && (
                  <span className="text-muted-foreground">, two disks with the same on both</span>
                )}
              </span>
              <span className="min-w-0 max-rail:order-last max-rail:col-span-full">
                <Level full={p.allocBytes / p.sizeBytes} />
              </span>
              <span
                className={cn('text-right', wrong || full ? 'text-bad' : 'text-muted-foreground')}
              >
                {wrong
                  ? 'Has a fault'
                  : full
                    ? `${bytes(p.freeBytes)} left`
                    : amount({ used: p.allocBytes, total: p.sizeBytes })}
              </span>
            </li>
          )
        })}
        {n > 0 && (
          <li className={DISK_LINE}>
            <span className="text-muted-foreground">Health</span>
            <span className={bad.length > 0 ? 'text-bad' : undefined}>
              {bad.length > 0
                ? `${bad.map((d) => d.device).join(' and ')} is failing`
                : `${num(n)} ${n === 1 ? 'disk, healthy' : 'disks, all healthy'}`}
            </span>
          </li>
        )}
        {last.length > 0 && now !== null && (
          <li className={DISK_LINE}>
            <span className="text-muted-foreground">Last long test</span>
            <span>{whenOf(now / 1000 - Math.max(...last) * 3600, now)}</span>
          </li>
        )}
      </ul>
    </Part>
  )
}
const DISK =
  'grid min-h-11 grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)_130px] items-center gap-x-3.5 py-2 text-ui max-rail:grid-cols-[minmax(0,1fr)_auto] max-rail:gap-y-2 max-rail:py-3'
const DISK_LINE = 'flex min-h-11 items-center justify-between gap-5 py-2 text-ui'

function AppsOnIt() {
  const modules = useModules()
  const { tiles } = useTiles(modules)
  const all = allPages(modules).find((p) => p.key === 'apps:apps')
  if (tiles === null || tiles.length === 0) return null
  return (
    <Part
      title="Apps on it"
      place="computers/home#Apps on it"
      aside={all && <All to={all.to}>{`All ${num(tiles.length)}`}</All>}
    >
      <ul className="m-0 mt-4 flex list-none flex-wrap gap-x-[22px] gap-y-4 p-0">
        {tiles.map(({ owner, down, href }) => {
          const to = ownerTo(owner, modules)
          const says = `${owner.name}${down ? ', does not answer' : ''}`
          const face = (
            <OwnerPicture owner={owner} className={cn((down || href === null) && 'opacity-45')} />
          )
          return (
            <li key={`${owner.kind} ${owner.id}`}>
              {to === null ? (
                <span title={says}>{face}</span>
              ) : (
                <Link
                  {...to}
                  title={says}
                  aria-label={says}
                  className="relative block text-foreground after:absolute after:-inset-1.5"
                >
                  {face}
                </Link>
              )}
            </li>
          )
        })}
      </ul>
    </Part>
  )
}
