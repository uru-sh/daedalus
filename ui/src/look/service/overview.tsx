import { Link } from '@tanstack/react-router'
import { type ReactNode, useState } from 'react'
import { Ago } from '../../components/ago'
import { useLines } from '../../components/log/read'
import { useLastHour } from '../../components/server/reads'
import { versionsOf, versionWords } from '../../components/service/changed'
import type { Asked, useHealth } from '../../components/service/health'
import { serviceTo } from '../../components/shell/open'
import { useWait } from '../../components/together'
import type { Owner, Run, Scene, ServiceCopies } from '../../host/controller/generated'
import { called } from '../../lib/called'
import { cn } from '../../lib/cn'
import { bytes, ms, num } from '../../lib/format'
import { groupLogs, LEVELS } from '../../lib/log-format'
import { sayOf } from '../../lib/log-lines'
import type { LogSource } from '../../lib/log-source'
import { type ModuleWeb, webPublicAfter } from '../../lib/module-switch'
import type { Service } from '../../lib/services'
import type { UpdatesData } from '../../modules/system/data/updates'
import { Level } from '../graph'
import { Line, Lines, Two, Words } from '../happened/bits'
import { All, LEADS, Open, Part, Unread } from '../part'
import { OpenDays } from './open-days'
import { LookPast } from './past'
import { SoonLines } from './soon'

// A service's first page: what it holds, as its own module draws it, what happened to it and what it
// wrote last at the left; how it is, who can open it and which version runs at the right.

export type Says = { bad: boolean; says: string } | null | undefined

export function LookServiceOverview({
  s,
  owner,
  asked,
  health,
  state,
  runs,
  copies,
  web,
  updates,
  refused,
  scene,
  own,
}: {
  s: Service
  owner: Owner
  asked: Asked
  health: ReturnType<typeof useHealth>
  state: Says
  runs: readonly Run[] | null
  copies: ServiceCopies | null
  web: readonly ModuleWeb[]
  updates: UpdatesData | null
  refused: boolean
  scene: Scene | null
  /** What its module draws. */
  own: ReactNode
}) {
  const logs = s.logs ?? runs?.find((r) => r.container !== null && r.logs !== null)?.logs ?? null
  return (
    <Two
      beside={
        <>
          <Now s={s} asked={asked} health={health} state={state} runs={runs} copies={copies} />
          {asked.probe !== null && <OpenDays health={health} place="service#days" />}
          {web.length > 0 && <Who s={s} web={web} />}
          <Version s={s} containers={asked.containers} updates={updates} refused={refused} />
        </>
      }
    >
      {scene !== null && <OnNow scene={scene} />}
      <div className="@container/page grid gap-y-10 empty:hidden [&>*]:min-w-0">{own}</div>
      <LookPast owner={owner} containers={s.runs ?? null} all={s.id} />
      {logs !== null && (
        <Part
          title="What it wrote last"
          place="service#lines"
          aside={<All to={serviceTo(s.id, 'logs')}>All of it</All>}
        >
          <LastLines key={JSON.stringify(logs)} source={logs} />
        </Part>
      )}
    </Two>
  )
}

/* ── the left ─────────────────────────────────────────────────────────── */

/** What goes on in it this minute: the film, the game. */
function OnNow({ scene }: { scene: Scene }) {
  const [bad, setBad] = useState(false)
  return (
    <Part title="On now" place="service#on-now" aside={scene.says}>
      <div className="mt-3 flex items-end gap-5 max-rail:flex-col max-rail:items-stretch">
        {scene.picture !== null && !bad && (
          <span className="relative block aspect-16/10 w-[300px] flex-none overflow-hidden rounded-lg after:absolute after:inset-0 after:rounded-[inherit] after:shadow-[inset_0_0_0_1px_var(--edge)] max-rail:w-full">
            <img
              src={scene.picture}
              alt=""
              onError={() => setBad(true)}
              className="absolute inset-0 size-full object-cover object-top"
            />
          </span>
        )}
        <div className="min-w-0 flex-1">
          <p className="m-0 mb-3 font-light text-[28px] leading-8 tracking-[-0.03em] [overflow-wrap:anywhere]">
            {scene.name}
          </p>
          {scene.done !== null && <Level full={scene.done} />}
        </div>
      </div>
    </Part>
  )
}

const clock = new Intl.DateTimeFormat('en-GB', { timeStyle: 'medium' })

/** The last five lines it wrote, read once. */
function LastLines({ source }: { source: LogSource }) {
  const { lines, state, again } = useLines({ source, window: '24h', filter: '' }, false)
  if (state === 'reading')
    return (
      <div className="mt-3 grid gap-2.5 border-line border-t pt-3.5">
        {[62, 48, 71, 55, 40].map((w) => (
          <Open key={w} w={`${String(w)}%`} h={12} />
        ))}
      </div>
    )
  if (state === 'failed') return <Unread again={again} />
  const rows = state === 'unlisted' ? [] : groupLogs(lines).slice(-5).reverse()
  if (rows.length === 0)
    return (
      <p className="m-0 mt-3 border-line border-t py-[11px] text-muted-foreground text-note">
        {state === 'unlisted' ? 'It cannot be read from here.' : 'Nothing in 24 hours.'}
      </p>
    )
  return (
    <ol className="m-0 mt-3 list-none border-line border-t p-0 pt-2 font-mono text-[12.5px] leading-[18px]">
      {rows.map((r) => (
        <li key={r.id} className="flex min-w-0 gap-2.5 py-0.5">
          <time className="flex-none text-muted-foreground tabular-nums">
            {clock.format(Number(BigInt(r.atNs) / 1000000n))}
          </time>
          <span
            className={cn(
              'w-14 flex-none',
              r.level === 'error' || r.level === 'fatal'
                ? 'font-medium text-bad'
                : r.level === 'warn'
                  ? 'font-medium'
                  : 'text-muted-foreground',
            )}
          >
            {r.level === 'other' ? '' : LEVELS[r.level].label}
          </span>
          <span className="min-w-0 truncate">{sayOf(r)}</span>
        </li>
      ))}
    </ol>
  )
}

/* ── the right ────────────────────────────────────────────────────────── */

const few = (n: number) =>
  n >= 10 || n === 0 ? n.toFixed(0) : n < 0.1 ? 'Under 0.1' : n.toFixed(1)

function Now({
  s,
  asked,
  health,
  state,
  runs,
  copies,
}: {
  s: Service
  asked: Asked
  health: ReturnType<typeof useHealth>
  state: Says
  runs: readonly Run[] | null
  copies: ServiceCopies | null
}) {
  const hour = useLastHour().value
  const hours = health.value?.hours
  const last = (k: 'answers' | 'memory' | 'cpu') =>
    (hours?.[k] ?? []).filter((n) => n !== null).at(-1)
  // A quarter of an hour each, said as so many a minute.
  const quarters = (hours?.requests ?? []).slice(-4).filter((n) => n !== null)
  const [answers, memory, cpu] = [last('answers'), last('memory'), last('cpu')]
  const mine = new Set(
    (runs ?? []).flatMap((r) => (r.logs === null ? [] : [JSON.stringify(r.logs)])),
  )
  const from = hour?.sources.filter((x) => mine.has(JSON.stringify(x.source))) ?? []
  const errors = from.reduce((n, x) => n + x.errors, 0)
  return (
    <Part title="Now" place="service#now" aside={<All to={serviceTo(s.id, 'logs')}>Logs</All>}>
      <Lines label="Now">
        {state === null ? (
          <Line name="State">
            <Open w={56} h={12} />
          </Line>
        ) : (
          state !== undefined && (
            <Line name="State" bad={state.bad}>
              {state.says}
            </Line>
          )
        )}
        {health.value === null &&
          !health.failed &&
          ['Answers in', 'Processor', 'Memory'].map((name) => (
            <Line key={name} name={name}>
              <Open w={48} h={12} />
            </Line>
          ))}
        {answers !== undefined && <Line name="Answers in">{ms(answers)}</Line>}
        {quarters.length > 0 && (
          <Line name="Asked, last hour">
            {`${num(Math.round(quarters.reduce((a, b) => a + b, 0) * 15))} times`}
          </Line>
        )}
        {hour != null && from.length > 0 && (
          <Line name="Errors, last hour" bad={errors > 0}>
            {errors === 0 ? 'None' : num(errors)}
          </Line>
        )}
        {cpu !== undefined && <Line name="Processor">{`${few(cpu)}%`}</Line>}
        {memory !== undefined && <Line name="Memory">{bytes(memory)}</Line>}
        {asked.probe === null && <Line name="Asked if it is up">No, it has no page</Line>}
        {copies !== null && (
          <Line name="Last copy">
            {copies.lastAt === null ? (
              <span title={copies.says}>Not copied</span>
            ) : (
              <Ago at={copies.lastAt * 1000} />
            )}
          </Line>
        )}
        {health.failed && health.value === null && <Words>What it uses could not be read.</Words>}
      </Lines>
    </Part>
  )
}

function Who({ s, web }: { s: Service; web: readonly ModuleWeb[] }) {
  return (
    <Part
      title="Who can open it"
      place="service#who"
      aside={<All to={serviceTo(s.id, 'settings')}>Change</All>}
    >
      <Lines label="Who can open it">
        <Line name="Away from home">
          {web.some(webPublicAfter) ? 'Yes, with the address' : 'No'}
        </Line>
        {web.map((w) => (
          <Line key={w.name} name={web.length === 1 ? 'Address' : called(w.name)}>
            <a
              href={`https://${w.hostname}`}
              target="_blank"
              rel="noreferrer"
              className={cn(LEADS, 'hover:underline')}
            >
              {w.hostname}
            </a>
          </Line>
        ))}
      </Lines>
    </Part>
  )
}

const MANY = 3

function Version({
  s,
  containers,
  updates,
  refused,
}: {
  s: Service
  containers: readonly string[]
  updates: UpdatesData | null
  refused: boolean
}) {
  useWait(updates === null && !refused)
  const all = updates === null ? null : versionsOf(updates, containers)
  if (all?.length === 0) return null
  const to = serviceTo(s.id, 'changed')
  const first = all?.[0]
  const words = first === undefined ? null : versionWords(first, containers)
  const rest = all?.slice(1) ?? []
  const read = first?.kind === undefined ? null : words?.newer === true ? first.ceremony : null
  return (
    <Part title="Version" place="service#version" aside={<All to={to}>What is new</All>}>
      <Lines label="Version">
        {words === null && refused ? (
          <Words>This could not be read.</Words>
        ) : words === null ? (
          <SoonLines n={2} />
        ) : (
          <>
            <Line name={words.base === null ? 'Installed' : `Built on ${words.base}`}>
              {words.runs}
            </Line>
            {words.newer && <Line name="Ready">{words.next ?? 'A newer one'}</Line>}
            {words.newest && <Line name="Ready">It is the newest</Line>}
          </>
        )}
        {read !== null && (
          <Words>
            <b className="font-medium text-foreground">Read first:</b> {read}
          </Words>
        )}
        {rest.slice(0, MANY).map((r) => {
          const w = versionWords(r, containers)
          return (
            <Line key={r.container} name={called(r.container)}>
              {w.newer ? `${w.runs}, ${w.next ?? 'a newer one'} is ready` : w.runs}
            </Line>
          )
        })}
        {rest.length > MANY && (
          <li className="border-line border-t py-2.5 text-ui">
            <Link {...to} activeProps={{}} className={cn(LEADS, 'hover:underline')}>
              {`${String(rest.length - MANY)} more parts`}
            </Link>
          </li>
        )}
      </Lines>
    </Part>
  )
}
