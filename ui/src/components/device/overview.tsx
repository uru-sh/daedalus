import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import type { Session } from '../../host/controller/generated'
import { called } from '../../lib/agent/updates'
import { cn } from '../../lib/cn'
import type { DevicePart, DeviceTab } from '../../lib/devices'
import { bytes, num, rate } from '../../lib/format'
import { markOf } from '../../lib/marks'
import { Quietly, ROWS } from '../../look/computers/bits'
import { howIs } from '../../look/computers/facts'
import { All, Part } from '../../look/part'
import { Ago } from '../ago'
import { Level as OverTime } from '../figure'
import type { deviceTo } from '../shell/open'
import { gameWords, linkWords, tunnelWords } from '../this-computer/words'
import { type DotState, Section } from '../viz'
import { Code, Face, type LineRow, OpenRow } from './kit'
import { isLive, stepSaid } from './runs'
import type { View } from './view'

export type To = (tab: DeviceTab, part?: DevicePart) => ReturnType<typeof deviceTo>

/** Two sessions side by side; the rest are a line away. */
const TILES = 4

/** "nixos", from what the session is called or where it runs. */
const sessionName = (s: Session): string =>
  s.name ?? s.cwd?.split(/[\\/]/).filter(Boolean).at(-1) ?? 'A session'

export function WorkingNow({ v, to }: { v: View; to: To }) {
  const { d, here, claude } = v
  const s = d.status
  const titles = new Map(claude?.roster?.transcripts.map((t) => [t.id, t.title]))
  const sessions = (claude?.report?.sessions ?? [])
    .filter((x) => x.alive)
    .sort((a, b) => Number(b.status === 'busy') - Number(a.status === 'busy'))
  const count = s?.claude?.sessions ?? sessions.length
  const rows: ReactNode[] = []
  if (sessions.length === 0 && count > 0)
    rows.push(
      <OpenRow
        key="claude"
        to={to('work')}
        face={<Face src="/icon-claude.svg" />}
        name="Claude"
        side={`${num(count)} ${count === 1 ? 'session' : 'sessions'}`}
      />,
    )
  for (const r of (s?.runners?.runs ?? []).filter(isLive))
    rows.push(
      <OpenRow
        key={r.name}
        to={to('work')}
        face={<Face src="/icon-github.svg" invert />}
        name={r.job ?? 'A job from GitHub'}
        sub={r.repo}
        side={stepSaid(r.step)}
      />,
    )
  for (const [id, g] of Object.entries(here?.c.dashboard?.games ?? {}))
    if (g.running)
      rows.push(
        <OpenRow
          key={id}
          to={to('work')}
          face={<Face src={gameIcon(id)} />}
          name={g.name}
          sub={g.detail ?? undefined}
          side={gameWords(g)[1]}
        />,
      )
  for (const x of sessions.slice(0, TILES).reverse())
    rows.unshift(
      <OpenRow
        key={x.pid}
        to={to('work')}
        face={<Face src="/icon-claude.svg" />}
        name={titles.get(x.transcript_id ?? '') ?? sessionName(x)}
        sub={x.status === 'busy' ? 'Claude is working' : 'Waiting for you'}
        side={
          x.status !== 'busy' && x.last_activity_at !== null ? (
            <Ago at={x.last_activity_at} />
          ) : undefined
        }
      />,
    )
  const more = sessions.length > TILES && (
    <p className="m-0 text-ui text-muted-foreground">
      And {num(sessions.length - TILES)} more in{' '}
      <Link {...to('work')} className="font-medium">
        Work
      </Link>
      .
    </p>
  )
  if (s === null) return null
  return (
    <Part
      title="Working now"
      place="device/overview#Working now"
      aside={<All to={to('work')}>All of its work</All>}
    >
      {rows.length === 0 ? <Quietly>Nothing right now.</Quietly> : <ul className={ROWS}>{rows}</ul>}
      {more}
    </Part>
  )
}

export const gameIcon = (id: string): string => markOf(id) ?? '/icon.svg'

const DOT: Record<string, DotState> = { ok: 'ok', warn: 'warn', bad: 'bad', muted: 'off' }

export function connectionRows(v: View): LineRow[] {
  const { d, here } = v
  const { node: n, status: s } = d
  const l = s?.controller ?? null
  const words = here === null ? null : linkWords(here.c)
  // Away, what it last said of its way home is no longer so.
  const tunnel = here === null && n.connected !== true ? null : (l?.tunnel ?? null)
  const state: ReactNode =
    words !== null ? (
      <State dot={DOT[words.tone] ?? 'off'}>{words.title}</State>
    ) : n.connected === null ? (
      <State dot="off">Not known now</State>
    ) : n.connected ? (
      <State dot="ok">Connected</State>
    ) : (
      <State dot={n.away === 'no-answer' ? 'bad' : 'off'}>{howIs(n, null, Date.now()).word}</State>
    )
  return [
    { k: 'State', v: state },
    ...(l?.since == null || n.connected !== true ? [] : [{ k: 'Since', v: <Ago at={l.since} /> }]),
    ...(n.connected === false ? [{ k: 'Last seen', v: <Ago at={n.lastSeenAt} /> }] : []),
    ...(n.lanIp === null ? [] : [{ k: 'On the network', v: <Code>{n.lanIp}</Code> }]),
    { k: 'Daedalus', v: called(s?.version ?? n.agentVersion, s) },
    ...(tunnel === null
      ? []
      : [
          {
            k: 'Away from home',
            v: <State dot={DOT[tunnelWords(tunnel)[0]] ?? 'off'}>{tunnelWords(tunnel)[1]}</State>,
          },
        ]),
    ...[],
  ]
}

export function State({ dot, children }: { dot: DotState; children: ReactNode }) {
  return (
    <span className={cn((dot === 'bad' || dot === 'warn') && 'font-medium text-bad')}>
      {children}
    </span>
  )
}

/** What this computer and the server say to each other: counted on this computer alone. */
export function Traffic({ v }: { v: View }) {
  const t = v.here?.c.dashboard?.traffic ?? null
  if (v.here === null || t === null) return null
  // The last one is still filling.
  const past = t.history.slice(0, -1)
  const per = t.bucket_secs || 1
  const now = past.at(-1)
  const both = past.map((b) => (b.sent + b.received) / per)
  return (
    <Section
      title="To and from your home"
      place="device/overview#To and from your home"
      aside={now === undefined ? undefined : rate((now.sent + now.received) / per)}
    >
      <OverTime
        title="The last 10 minutes"
        values={both}
        hours={(both.length * per) / 3600}
        show={rate}
      />
      <p className="m-0 text-ui text-muted-foreground tabular-nums">
        {bytes(t.sent.bytes)} sent and {bytes(t.received.bytes)} received since it started
      </p>
    </Section>
  )
}
