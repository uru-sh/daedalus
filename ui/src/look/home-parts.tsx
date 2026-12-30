import { Link } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { disksOf } from '../components/device/view'
import { usePlaying } from '../components/home/reads'
import { useNow } from '../components/poll'
import { useBroke, useHost, usePools } from '../components/server/reads'
import { useModules } from '../components/tab-status'
import { client } from '../lib/client'
import { cn } from '../lib/cn'
import { bytes } from '../lib/format'
import {
  faceOf,
  happenedTo,
  lineOf as lineOfEvent,
  ownerTo,
  timeOf,
  told,
  whenOf,
} from '../lib/home'
import { homeComputer } from '../lib/home-computer'
import { FEW, type Tile } from '../lib/home-tiles'
import { hasStart } from '../lib/operation'
import { fetchNodeSystemFn } from '../server/machines'
import { HAPPENED, OwnerPicture, Small } from './face'
import type { Computer } from './facts'
import { Graph, Level } from './graph'
import { ALL, All, LEADS, LINES, Open, Part, Unread } from './part'
import { useActivity, useList, useTiles, useVerdict } from './reads'

// The parts of Home under its picture. Each reads for itself and says so alone when it could not.

export function Apps() {
  const modules = useModules()
  const { tiles, failed } = useTiles(modules)
  const [all, setAll] = useState(false)
  const shown = tiles === null ? [] : all ? tiles : tiles.slice(0, FEW)
  return (
    <Part
      title="Apps"
      place="home#Your apps"
      aside={
        <>
          {/* A server without a domain keeps the page it began on. */}
          {hasStart() && client.phone === null && (
            <All to={{ to: '/start' }}>First apps and your phone</All>
          )}
          {tiles !== null && tiles.length > FEW && (
            <button type="button" aria-expanded={all} className={ALL} onClick={() => setAll(!all)}>
              {all ? 'Fewer' : `All ${String(tiles.length)}`}
            </button>
          )}
        </>
      }
    >
      {tiles === null && failed ? (
        <Unread again={() => void useList.again()} />
      ) : tiles !== null && tiles.length === 0 ? (
        <NoApps />
      ) : (
        <ul
          className={cn(
            'mt-[18px] mb-0 grid list-none grid-cols-8 gap-y-[26px] p-0',
            // The first and the last stand on the edges of the page.
            'max-rail:grid-cols-4 max-rail:gap-x-1.5 max-rail:gap-y-[18px] rail:flex rail:flex-wrap rail:justify-between',
            all && 'rail:grid rail:grid-cols-[repeat(8,64px)]',
          )}
        >
          {tiles === null
            ? Array.from({ length: FEW }, (_, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: they are all the same.
                <li key={i} className="grid w-16 justify-items-center gap-2.5 max-rail:w-auto">
                  <Open w={64} h={64} />
                  <Open w={52} h={12} className="my-[3px]" />
                </li>
              ))
            : shown.map((t) => <App key={`${t.owner.kind} ${t.owner.id}`} tile={t} />)}
        </ul>
      )}
    </Part>
  )
}

function NoApps() {
  return (
    <div className="mt-3 border-line border-t pt-4 text-ui">
      <p className="m-0 text-muted-foreground">No app is here yet.</p>
      <Link to="/catalog" className={cn(LEADS, 'mt-1 inline-block hover:underline')}>
        Add the first one
      </Link>
    </div>
  )
}

/** It opens the app itself; one that is down or off opens its page here. */
function App({ tile: { owner, href, down } }: { tile: Tile }) {
  const modules = useModules()
  const here = ownerTo(owner, modules)
  const dim = down || href === null
  const face = (
    <>
      <OwnerPicture owner={owner} size={2} className={cn(dim && 'opacity-45')} />
      <span
        className={cn(
          '-mx-[30px] text-center decoration-2 decoration-gold underline-offset-[5px] group-hover/app:underline max-rail:mx-0 max-rail:max-w-full max-rail:whitespace-normal max-rail:leading-[15px] max-rail:[overflow-wrap:anywhere]',
          down ? 'text-bad' : href === null ? 'text-muted-foreground' : 'text-foreground',
        )}
      >
        {owner.name}
        {down && <span className="sr-only">, does not answer</span>}
      </span>
    </>
  )
  const box =
    'group/app grid w-16 content-start justify-items-center gap-2.5 whitespace-nowrap text-note no-underline hover:no-underline max-rail:w-auto max-rail:gap-2 max-rail:text-axis'
  return (
    <li className="min-w-0">
      {dim && here !== null ? (
        <Link {...here} className={box}>
          {face}
        </Link>
      ) : (
        <a href={href ?? '/'} target="_blank" rel="noreferrer" className={box}>
          {face}
        </a>
      )}
    </li>
  )
}

/** What is on at home now; nothing when nothing is. */
export function Playing() {
  const { value } = usePlaying()
  const modules = useModules()
  if (value === null || value.now.length === 0) return null
  return (
    <Part title="On now" place="home#Playing now" className="mt-8">
      <ul
        className={cn(
          LINES,
          'grid grid-cols-3 gap-x-12 max-[77.5rem]:grid-cols-2 max-rail:grid-cols-1',
        )}
      >
        {value.now.map((s) => {
          const to = ownerTo(s.owner, modules)
          const line = (
            <>
              {s.owner === null ? <Small name="activity" /> : <OwnerPicture owner={s.owner} />}
              <span className="min-w-0">
                <b className="block truncate font-medium text-ui">{s.name}</b>
                <span className="block truncate text-muted-foreground text-note">{s.says}</span>
              </span>
              {s.done === null ? null : (
                <span className="text-muted-foreground text-note">{Math.round(s.done * 100)}%</span>
              )}
            </>
          )
          const box = cn(
            LEADS,
            'grid min-h-[60px] grid-cols-[32px_minmax(0,1fr)_auto] items-center gap-x-3.5 py-2',
          )
          return (
            <li key={`${s.kind} ${s.name} ${s.screen ?? ''} ${String(s.since)}`}>
              {to === null ? (
                <div className={box}>{line}</div>
              ) : (
                <Link {...to} className={cn(box, 'hover:[&_b]:underline')}>
                  {line}
                </Link>
              )}
            </li>
          )
        })}
      </ul>
    </Part>
  )
}

type Room = { used: number; total: number }

/** How full each computer's disks are: the home's from its pools, another's from its own report. */
function useRooms(computers: readonly Computer[]): ReadonlyMap<string | null, Room> {
  const { value: pools } = usePools()
  const [rooms, setRooms] = useState<ReadonlyMap<string | null, Room>>(new Map())
  const ids = computers.flatMap((c) => c.id ?? []).join(' ')
  useEffect(() => {
    let live = true
    for (const id of ids.split(' ').filter(Boolean))
      fetchNodeSystemFn({ data: { id } }).then(
        (d) => {
          const disks = d?.telemetry == null ? [] : disksOf(d.telemetry)
          const total = disks.reduce((n, x) => n + (x.total_bytes ?? 0), 0)
          const free = disks.reduce((n, x) => n + (x.free_bytes ?? 0), 0)
          if (live && total > 0) setRooms((m) => new Map(m).set(id, { used: total - free, total }))
        },
        // A computer that says nothing of its disks has no bar.
        () => undefined,
      )
    return () => {
      live = false
    }
  }, [ids])
  const size = pools?.pools.reduce((n, p) => n + p.sizeBytes, 0) ?? 0
  if (size === 0) return rooms
  const used = pools?.pools.reduce((n, p) => n + p.allocBytes, 0) ?? 0
  return new Map(rooms).set(null, { used, total: size })
}

/** "9.8 of 22 TB": one unit where both have it. */
export function amount({ used, total }: Room): string {
  const [a, b] = [bytes(used), bytes(total)]
  const unit = b.split(' ').at(-1)
  return a.endsWith(` ${unit ?? ''}`) ? `${a.split(' ')[0] ?? a} of ${b}` : `${a} of ${b}`
}

export function Computers({
  computers,
  failed,
}: {
  computers: readonly Computer[] | null
  failed: boolean
}) {
  const rooms = useRooms(computers ?? [])
  return (
    <Part
      title="Computers"
      place="home#Computers"
      aside={
        <All to={{ to: '/computers' }}>
          {computers === null ? 'All' : `All ${String(computers.length)}`}
        </All>
      }
    >
      {failed ? (
        <Unread again={() => void useVerdict.again()} />
      ) : (
        <ul className={LINES}>
          {computers === null
            ? [0, 1, 2, 3].map((i) => (
                <li key={i} className={PC}>
                  <Open w={64} h={12} />
                  <Open w="100%" h={8} />
                  <Open w={72} h={12} className="justify-self-end" />
                </li>
              ))
            : computers.map((c) => {
                const room = rooms.get(c.id)
                return (
                  <li key={c.id ?? 'home'}>
                    <Link
                      {...(c.id === null
                        ? { to: '/computers/home' }
                        : { to: '/computers/$id', params: { id: c.id } })}
                      className={cn(LEADS, PC, 'hover:[&>b]:underline')}
                    >
                      <b className="truncate font-normal">{c.name}</b>
                      <span className="min-w-0 overflow-hidden">
                        {room !== undefined && <Level full={room.used / room.total} off={!c.on} />}
                      </span>
                      <span
                        className={cn(
                          'text-right text-note',
                          c.says === 'No answer' ? 'text-bad' : 'text-muted-foreground',
                        )}
                      >
                        {c.says !== 'On' ? c.says : room === undefined ? 'On' : amount(room)}
                      </span>
                    </Link>
                  </li>
                )
              })}
        </ul>
      )}
    </Part>
  )
}
const PC =
  'grid min-h-11 grid-cols-[96px_minmax(0,1fr)_104px] items-center gap-x-3.5 text-foreground text-ui'

/** The last six hours of the computer that keeps the home. */
const HOURS = 6
export function Load() {
  const { value: host, failed } = useHost()
  const { value: broke, failed: unread } = useBroke()
  const now = (useNow(true) ?? Date.now()) / 1000
  const day = broke?.machine?.cpu ?? []
  const line = day.slice(-Math.max(2, Math.round((day.length * HOURS) / 24)))
  const top = line.reduce<number>((m, v, i) => (v !== null && v > (line[m] ?? -1) ? i : m), 0)
  const at = (i: number) => now - HOURS * 3600 * (1 - i / Math.max(1, line.length - 1))
  const high = line[top]
  const ready = broke !== null && line.some((v) => v !== null)
  if ((host === null && failed) || (broke === null && unread))
    return (
      <Part title={homeComputer()} place="home#Load">
        <Unread
          again={() => {
            void useHost.again()
            void useBroke.again()
          }}
        />
      </Part>
    )
  return (
    <Part title={homeComputer()} place="home#Load" aside="Last 6 hours">
      <div className="mt-3 mb-2.5 flex items-baseline justify-between gap-3">
        <span className="whitespace-nowrap">
          {host === null ? (
            <Open w={150} h={24} className="my-1.5" />
          ) : (
            <>
              <span className="font-light text-[32px] leading-9 tracking-[-0.03em]">
                {host.cpuPct === null ? '–' : `${host.cpuPct.toFixed(0)}%`}
              </span>{' '}
              <span className="text-muted-foreground text-ui">processor now</span>
            </>
          )}
        </span>
        {ready && high != null && (
          <span className="text-right text-muted-foreground text-note">
            Highest {high.toFixed(0)}% at {timeOf(at(top))}
          </span>
        )}
      </div>
      {broke === null ? (
        <Open w="100%" h={96} />
      ) : ready ? (
        <Graph
          values={line}
          label={`Processor over the last ${String(HOURS)} hours, highest ${(high ?? 0).toFixed(0)}%`}
        />
      ) : (
        <p className="m-0 text-muted-foreground text-ui">Its last hours are not kept yet.</p>
      )}
      {ready && (
        <p className="m-0 mt-1.5 flex justify-between text-axis text-muted-foreground">
          {[0, 1, 2, 3, 4].map((i) => (
            <span key={i}>{timeOf(now - HOURS * 3600 * (1 - i / 4))}</span>
          ))}
        </p>
      )}
    </Part>
  )
}

const FEW_EVENTS = 4

export function Lately() {
  const { value, failed } = useActivity()
  const modules = useModules()
  const now = useNow(false) ?? Date.now()
  const events = told(value?.events ?? []).slice(0, FEW_EVENTS)
  return (
    <Part title="Lately" place="home#Lately" aside={<All to={{ to: '/lately' }}>All activity</All>}>
      {value === null && failed ? (
        <Unread again={() => void useActivity.again()} />
      ) : value !== null && events.length === 0 ? (
        <p className="m-0 mt-3 border-line border-t pt-4 text-muted-foreground text-ui">
          Nothing has happened yet.
        </p>
      ) : (
        <ul className={LINES}>
          {value === null
            ? [0, 1, 2, 3].map((i) => (
                <li key={i} className={EVENT}>
                  <Open w={32} h={32} />
                  <Open w={132} h={24} />
                </li>
              ))
            : events.map((e) => {
                const { name, what } = lineOfEvent(e, modules)
                const owner = faceOf(e.about[0], modules)
                const to = happenedTo(e, modules)
                const line = (
                  <>
                    {owner === null || owner.kind === 'os' ? (
                      <Small name={HAPPENED[e.kind]} />
                    ) : (
                      <OwnerPicture owner={owner} />
                    )}
                    <span className="min-w-0">
                      <b className="block truncate font-medium text-ui">{name}</b>
                      <span
                        className={cn(
                          'block truncate',
                          e.went === 'failed' ? 'text-bad' : 'text-muted-foreground',
                        )}
                      >
                        {what}
                      </span>
                    </span>
                    <span className="text-muted-foreground">{whenOf(e.at, now)}</span>
                  </>
                )
                return (
                  <li key={`${e.kind} ${String(e.at)} ${e.id ?? ''} ${name}`}>
                    {to === null ? (
                      <div className={EVENT}>{line}</div>
                    ) : (
                      <Link {...to} className={cn(LEADS, EVENT, 'hover:[&_b]:underline')}>
                        {line}
                      </Link>
                    )}
                  </li>
                )
              })}
        </ul>
      )}
    </Part>
  )
}
const EVENT =
  'grid min-h-[52px] grid-cols-[32px_minmax(0,1fr)_auto] items-center gap-x-3.5 text-note max-rail:min-h-14'
