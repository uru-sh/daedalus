import { Link } from '@tanstack/react-router'
import { detectionParts } from '../../../lib/build-display'
import { cn } from '../../../lib/cn'
import { ms, num } from '../../../lib/format'
import { dayOf } from '../../../lib/home'
import type { AppTabData } from '../../../lib/operation-types'
import { FACT_ROW, Fact, Facts } from '../../../look/app-facts'
import { All, LEADS, Open, Part } from '../../../look/part'
import { Ago } from '../../ago'
import { useCopies, type useHealth } from '../../service/health'
import { appTo } from '../../shell/open'
import { Days } from '../../viz'
import { buildTo } from '../build-words'
import type { AppRecord, LoaderData } from '../shared'

// The right side of an app's first page: how it is now, how it was this month, what it is built with.

export type Data = Extract<AppTabData, { kind: 'overview' }>
export type Frame = NonNullable<LoaderData>
export type Health = ReturnType<typeof useHealth>

export function Now({
  app,
  status,
  health,
  d,
}: {
  app: AppRecord
  status: Frame['status']
  health: Health
  d: Data
}) {
  const copies = useCopies().value?.services.find(
    (c) => c.owner.kind === 'app' && c.owner.id === app.name,
  )
  const last = (health.value?.hours.answers ?? []).filter((n) => n !== null).at(-1)
  const { pids, oomKills } = d.resources
  const killed = oomKills ?? 0
  const down = status?.containerUp === false || status?.healthy === false
  return (
    <Part title="Now" place="app#now" aside={<All to={appTo(app.name, 'logs')}>Logs</All>}>
      <Facts>
        <Fact k="State">
          <span className={down ? 'text-bad' : undefined}>
            {app.awaitingImage
              ? 'Not running yet'
              : status === null
                ? 'Not known'
                : status.containerUp === false
                  ? 'Stopped'
                  : status.healthy === false
                    ? 'Not answering'
                    : 'Running'}
          </span>
        </Fact>
        {status !== null && status.healthy === null && !app.awaitingImage && (
          <Fact k="Asked if it is up">No</Fact>
        )}
        {last !== undefined && <Fact k="Answers in">{ms(last)}</Fact>}
        <Fact k="Processes">
          {pids.used === null
            ? 'Not known'
            : pids.limit === null
              ? String(pids.used)
              : `${String(pids.used)} of ${String(pids.limit)}`}
        </Fact>
        {killed > 0 && (
          <Fact k="Stopped for memory">
            <span className="text-bad">{killed === 1 ? 'Once' : `${String(killed)} times`}</span>
          </Fact>
        )}
        <Fact k="Lines in its log, last hour">{num(d.logs1h)}</Fact>
        {copies !== undefined && (
          <Fact k="Last copy">
            {copies.lastAt === null ? copies.says : <Ago at={copies.lastAt * 1000} />}
          </Fact>
        )}
      </Facts>
    </Part>
  )
}

const WENT = { fine: 'ok', short: 'warn', long: 'bad', unknown: 'none' } as const
const minutes = (m: number) =>
  m < 60 ? `${String(m)} minutes` : `${String(Math.floor(m / 60))} h ${String(m % 60)} min`

/** How much of the last month it answered. */
export function Kept({ health, asked }: { health: Health; asked: boolean }) {
  if (!asked || (health.value !== null && health.value.days.length === 0)) return null
  const days = health.value?.days ?? []
  const known = days.filter((d) => d.down !== null)
  const down = known.reduce((n, d) => n + (d.down ?? 0), 0)
  const share = known.length === 0 ? null : 100 * (1 - down / (known.length * 1440))
  const times = known.filter((d) => (d.down ?? 0) > 0).length
  const now = Date.now()
  return (
    <Part
      title="Open in the last 30 days"
      place="app#open-in-the-last-30-days"
      // Never rounded up to all of it.
      {...(share === null
        ? {}
        : { aside: down === 0 ? '100%' : `${(Math.floor(share * 100) / 100).toFixed(2)}%` })}
    >
      <div className="mt-3">
        {health.value === null ? (
          health.failed ? (
            <p className="m-0 text-muted-foreground text-ui">This could not be read.</p>
          ) : (
            <Open w="100%" h={24} />
          )
        ) : (
          <Days
            days={days.map((d) => ({
              label: dayOf(d.at, now),
              state: WENT[d.went],
              note:
                d.down === null
                  ? 'not measured'
                  : d.down === 0
                    ? 'no outage'
                    : `down ${minutes(d.down)}`,
            }))}
          />
        )}
        <p className="m-0 mt-2 min-h-[18px] text-muted-foreground text-note">
          {health.value === null
            ? ''
            : share === null
              ? 'Not measured yet.'
              : times === 0
                ? 'It was never down.'
                : `Down on ${times === 1 ? 'one day' : `${String(times)} days`}, for ${minutes(down)}.`}
        </p>
      </div>
    </Part>
  )
}

/** What it is built with. */
export function Built({ app, build }: { app: string; build: NonNullable<Data['build']> }) {
  const [first, ...rest] = detectionParts(build.summary.resolvedStrategy, build.detection)
  const to = buildTo(app, build.summary.id)
  return (
    <Part title="How it is built" place="app#how-it-is-built" aside={<All to={to}>Its build</All>}>
      <div className="mt-3">
        {[first, ...rest].map(
          (p) =>
            p !== undefined && (
              <p key={p.text} className={cn(FACT_ROW, 'm-0')}>
                {p.code === true ? (
                  <>
                    <span className="flex-none text-muted-foreground">Starts with</span>
                    <code className="min-w-0 text-right">{p.text}</code>
                  </>
                ) : (
                  p.text
                )}
              </p>
            ),
        )}
        {build.warningCount > 0 && (
          <p className={cn(FACT_ROW, 'm-0')}>
            <Link {...to} className={cn(LEADS, 'text-bad hover:underline')}>
              {build.warningCount === 1 ? 'One warning' : `${String(build.warningCount)} warnings`}
            </Link>
          </p>
        )}
      </div>
    </Part>
  )
}
