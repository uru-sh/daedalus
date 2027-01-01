import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { buildDurationMs, isOpenBuild } from '../../../lib/build-display'
import { client } from '../../../lib/client'
import { cn } from '../../../lib/cn'
import { ms, num } from '../../../lib/format'
import { timeOf } from '../../../lib/home'
import { Fact, Facts, SIDE, SIDES } from '../../../look/app-facts'
import { Level } from '../../../look/graph'
import { All, LEADS, LINES, Open, Part } from '../../../look/part'
import { Ago } from '../../ago'
import { useHealth } from '../../service/health'
import { appTo } from '../../shell/open'
import { Trend } from '../../viz'
import { WHO } from '../app-hero'
import { buildSays, buildTo, liveBuild, useBuilds } from '../build-words'
import { CommitTitle } from '../commit-title'
import type { AppRecord } from '../shared'
import { Built, type Data, type Frame, type Health, Kept, Now } from './overview-now'

/** An app's first page: what it did and uses at the left, how it is and who can open it at the right. */
export function LookOverview({ frame, d }: { frame: Frame; d: Data }) {
  const { app, status } = frame
  const health = useHealth({
    probe: app.stage === 'off' ? null : app.name,
    containers: [`app-${app.name}`],
  })
  // `notes` is what the registry holds, whatever its shape: a mangled one shows as text.
  const notes = Object.entries((app.notes ?? {}) as Record<string, unknown>).map(
    ([k, v]): [string, string] => [k, typeof v === 'string' ? v : JSON.stringify(v)],
  )
  return (
    <div className={SIDES}>
      <div className={SIDE}>
        <Uses r={d.resources} />
        <Asked health={health} now={status?.rpm ?? null} />
        {app.sourceMode !== 'local' && <Changed app={app} />}
        <Looks frame={frame} />
        {notes.length > 0 && (
          <Part title="Why it is like this" place="app#why-it-is-like-this">
            <ul className={LINES}>
              {notes.map(([k, v]) => (
                <li key={k} className="py-2.5 text-ui">
                  {k}
                  <p className="m-0 max-w-[44rem] text-pretty text-muted-foreground">{v}</p>
                </li>
              ))}
            </ul>
          </Part>
        )}
      </div>
      <div className={SIDE}>
        <Now app={app} status={status} health={health} d={d} />
        <Kept health={health} asked={app.stage !== 'off'} />
        <Part
          title="Who can open it"
          place="app#who-can-open-it"
          aside={<All to={appTo(app.name, 'settings')}>Change</All>}
        >
          <Facts>
            <Fact k="People">{WHO[app.stage].replace(' can open it', '')}</Fact>
            <Fact k="Signs in">{SIGNS[app.authMode]}</Fact>
            {app.stage !== 'off' && <Fact k="Address">{app.effectiveHostname}</Fact>}
          </Facts>
        </Part>
        {d.build !== null && <Built app={app.name} build={d.build} />}
      </div>
    </div>
  )
}

const SIGNS: Record<AppRecord['authMode'], string> = {
  none: 'Nobody is asked',
  proxy: 'Before it opens',
  native: 'In the app',
}

/* ── the left ─────────────────────────────────────────────────────────── */

const mb = (n: number) => `${num(Math.round(n / (1024 * 1024)))} MB`
const cores = (n: number) => (n > 0 && n < 0.01 ? 'under 0.01' : n.toFixed(2))

/** What it uses this minute, of what it may. */
function Uses({ r }: { r: Data['resources'] }) {
  return (
    <Part title="What it uses" place="app#what-it-uses" aside="Now">
      <div className="mt-3 grid grid-cols-2 gap-x-6 rail:gap-x-10">
        <Figure
          value={r.memory.used === null ? null : mb(r.memory.used)}
          of={r.memory.limit === null ? 'memory' : `of ${mb(r.memory.limit)} memory`}
          full={r.memory.limit === null ? null : (r.memory.used ?? 0) / r.memory.limit}
          title="Files it has read count too, so an app that works with files sits at its limit and is fine."
        />
        <Figure
          value={r.cpu.used === null ? null : cores(r.cpu.used)}
          of={r.cpu.limit === null ? 'cores' : `of ${String(r.cpu.limit)} cores`}
          full={r.cpu.limit === null ? null : (r.cpu.used ?? 0) / r.cpu.limit}
        />
      </div>
    </Part>
  )
}

function Figure({
  value,
  of,
  full,
  title,
}: {
  value: string | null
  of: string
  /** 0 to 1; null where nothing holds it. */
  full: number | null
  title?: string
}) {
  return (
    <div className="min-w-0" title={title}>
      <p className="m-0 font-light text-[32px] leading-9 tracking-[-0.03em] max-rail:text-[28px]">
        {value ?? <span className="text-section">Not known</span>}
      </p>
      <p className="m-0 mt-1 mb-3 text-muted-foreground text-note">{of}</p>
      {full !== null && value !== null && <Level full={Math.min(1, full)} />}
    </div>
  )
}

/** How much it was asked this day. */
function Asked({ health, now }: { health: Health; now: number | null }) {
  const all = health.value?.hours.requests ?? []
  const read = all.flatMap((n, i) => (n === null ? [] : [{ n, ago: 1 - i / (all.length - 1) }]))
  const few = (n: number) => (n >= 10 || n === 0 ? n.toFixed(0) : n.toFixed(1))
  const end = Date.now() / 1000
  // Nothing is drawn of what nobody measured.
  if (health.value !== null && read.length < 2) return null
  return (
    <Part
      title="How much it is asked"
      place="app#how-much-it-is-asked"
      aside={now === null ? 'Last 24 hours' : `${now.toFixed(1)} a minute now`}
    >
      <div className="mt-4">
        {health.value === null ? (
          health.failed ? (
            <p className="m-0 text-muted-foreground text-ui">This could not be read.</p>
          ) : (
            <Open w="100%" h={76} />
          )
        ) : (
          <Trend
            values={read.map((r) => r.n)}
            height={76}
            say={(n, i) => `${timeOf(end - (read[i]?.ago ?? 0) * 86_400)}: ${few(n)} a minute`}
          />
        )}
        <p className="m-0 mt-2 flex justify-between text-axis text-muted-foreground">
          <span>24 hours ago</span>
          {read.length > 0 && <span>Most {few(Math.max(...read.map((r) => r.n)))} a minute</span>}
          <span>Now</span>
        </p>
      </div>
    </Part>
  )
}

/** Its last changes, and which of them people see. */
function Changed({ app }: { app: AppRecord }) {
  const { value } = useBuilds(app.name)
  const live = value === null ? undefined : liveBuild(value)
  return (
    <Part
      title="What changed"
      place="app#what-changed"
      aside={<All to={appTo(app.name, 'deployments')}>All of it</All>}
    >
      <ul className={LINES}>
        {value === null ? (
          [220, 180, 200].map((w) => (
            <li key={w} className="flex h-10 items-center max-rail:h-[46px]">
              <Open w={w} h={12} />
            </li>
          ))
        ) : value.length === 0 ? (
          <li className="py-2.5 text-muted-foreground text-ui">
            Nothing was built yet. The next push is.
          </li>
        ) : (
          value.slice(0, 4).map((b) => {
            const took = isOpenBuild(b.state) ? null : buildDurationMs(b, 0)
            const word = b === live ? 'Live' : b.state === 'succeeded' ? null : buildSays(b.state)
            return (
              <li key={b.id}>
                <Link
                  {...buildTo(app.name, b.id)}
                  className={cn(
                    LEADS,
                    'group/row flex min-h-10 items-center gap-4 py-2 text-ui max-rail:min-h-[46px]',
                  )}
                  title={took === null ? undefined : `Built in ${ms(took)}`}
                >
                  <span className="min-w-0 flex-1 truncate group-hover/row:underline group-hover/row:decoration-2 group-hover/row:decoration-gold group-hover/row:underline-offset-4">
                    <CommitTitle app={app.name} sha={b.sha} />
                  </span>
                  {word !== null && (
                    <span className={cn('flex-none', b.state === 'failed' && 'text-bad')}>
                      {word}
                    </span>
                  )}
                  <span className="w-24 flex-none text-right text-muted-foreground tabular-nums max-rail:w-auto">
                    <Ago at={b.createdAt} />
                  </span>
                </Link>
              </li>
            )
          })
        )}
      </ul>
    </Part>
  )
}

/** Its page, as it was when its last change went live. */
function Looks({ frame: { app, deployShot } }: { frame: Frame }) {
  const [bad, setBad] = useState(false)
  if (deployShot === null || bad) return null
  return (
    <Part
      title="How it looks"
      place="app#how-it-looks"
      aside={
        deployShot.at === null ? undefined : (
          <span>
            Taken <Ago at={deployShot.at} />
          </span>
        )
      }
    >
      <a
        href={`https://${app.effectiveHostname}`}
        target="_blank"
        rel="noreferrer"
        aria-label="Open it"
        className="relative mt-3 block aspect-16/10 overflow-hidden rounded-lg after:absolute after:inset-0 after:rounded-[inherit] after:shadow-[inset_0_0_0_1px_var(--edge)]"
      >
        <img
          src={client.picture(`deploy-shot/${app.name}?v=${deployShot.v}`)}
          alt=""
          onError={() => setBad(true)}
          className="absolute inset-0 size-full object-cover object-top"
        />
      </a>
    </Part>
  )
}
