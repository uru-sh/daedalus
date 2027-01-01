import { Link } from '@tanstack/react-router'
import { type ReactNode, useState } from 'react'
import { GuardedAwait } from '../../components/error'
import { PlaceHead } from '../../components/place-head'
import { useNow } from '../../components/poll'
import { useModules } from '../../components/tab-status'
import { TAB, TAB_ON, TAB_ROW } from '../../components/tabs'
import { Button } from '../../components/ui/button'
import { Find } from '../../components/ui/find'
import { useAction } from '../../components/use-action'
import type { Activity } from '../../host/controller/generated'
import { cn } from '../../lib/cn'
import { num } from '../../lib/format'
import { told } from '../../lib/home'
import { useSettled } from '../../lib/settled'
import { fetchActivity } from '../../server/runs'
import { Open, Part } from '../part'
import { Axis, Columns, Line, Lines, Nothing, ROW, ROWS, Two, Words } from './bits'
import { EventRow, wordsOf } from './event'
import { DAYS, dateOf, eachDay, KEPT, type Kept, keptBy, longDay } from './words'

// Activity in the new look: what happened by day at the left, how much of it there was at the right.

export function LookActivity({ first, many }: { first: Promise<Activity>; many: number }) {
  const [find, setFind] = useState('')
  const none = useSettled('activity', first)?.events.length === 0
  return (
    <>
      <PlaceHead
        page="/lately"
        aside={none ? undefined : <Find label="Find in activity" value={find} onChange={setFind} />}
      >
        {none ? 'Nothing has happened yet.' : 'What happened, who asked for it, and when.'}
      </PlaceHead>
      <GuardedAwait resetKey="lately" promise={first} fallback={<Coming />}>
        {(a) =>
          a.events.length === 0 && a.unread.length === 0 ? (
            <Nothing
              title="It starts with your first app"
              act={
                <Button asChild>
                  <Link to="/catalog">Choose an app</Link>
                </Button>
              }
            >
              Updates, new versions, settings and restarts are listed here, with who asked for them.
            </Nothing>
          ) : (
            <Days key={a.checkedAt} first={a} many={many} find={find.trim().toLowerCase()} />
          )
        }
      </GuardedAwait>
    </>
  )
}

function Days({ first, many, find }: { first: Activity; many: number; find: string }) {
  const now = useNow(false) ?? Date.now()
  const modules = useModules()
  const [as, setAs] = useState<Kept>('all')
  const [{ events, next }, set] = useState({ events: first.events, next: first.next })
  const { run, busy, error } = useAction()
  const all = told(events)
  const days = new Map<string, Activity['events']>()
  for (const e of all) {
    if (as !== 'all' && keptBy(e) !== as) continue
    if (find !== '' && !wordsOf(e, modules).toLowerCase().includes(find)) continue
    const d = longDay(e.at, now)
    days.set(d, [...(days.get(d) ?? []), e])
  }
  const earlier = () => {
    if (next === null) return
    run(
      async () => {
        const more = await fetchActivity({ data: { limit: many, before: next } })
        set({ events: [...events, ...more.events], next: more.next })
      },
      // Nothing changed: reading the page again would fold the older ones away.
      { invalidate: false },
    )
  }
  return (
    <>
      <div className="mb-[26px] flex max-rail:mb-[22px]">
        <div className={TAB_ROW}>
          {KEPT.map((k) => (
            <button
              key={k.id}
              type="button"
              aria-pressed={k.id === as}
              className={cn(
                TAB,
                'border-x-0 border-t-0 bg-transparent px-0',
                k.id === as && TAB_ON,
              )}
              onClick={() => setAs(k.id)}
            >
              {k.label}
            </button>
          ))}
          <Link to="/logs" className={cn(TAB, 'ml-auto max-rail:hidden')}>
            Logs
          </Link>
        </div>
      </div>
      <Two
        beside={
          <>
            <Counted events={all} now={now} whole={next === null} />
            {first.unread.length > 0 && (
              <Part title="Not all of it" place="home/lately#Not all of it">
                <Lines label="Not all of it">
                  <Words>Not all of it could be read now, so something may be missing here.</Words>
                </Lines>
              </Part>
            )}
          </>
        }
      >
        {days.size === 0 && (
          <p className="m-0 text-muted-foreground text-ui">
            {find === ''
              ? 'Nothing of this kind yet.'
              : next === null
                ? 'Nothing here has these words.'
                : 'Nothing read so far has these words. Show earlier to look further back.'}
          </p>
        )}
        {[...days].map(([d, list]) => (
          <Part key={d} title={d} place={`home/lately#${d === 'Today' ? 'Now' : 'Earlier'}`}>
            <ul className={ROWS} aria-label={d}>
              {list.map((e) => (
                <EventRow key={`${e.kind} ${String(e.at)} ${e.id ?? ''} ${e.says}`} e={e} />
              ))}
            </ul>
          </Part>
        ))}
        {next !== null && (
          <div className="-mt-3.5 flex items-center gap-3">
            <Button type="button" variant="outline" disabled={busy} onClick={earlier}>
              {busy ? 'Reading' : 'Show earlier'}
            </Button>
            {error !== null && (
              <span role="alert" className="text-bad text-ui">
                {error}
              </span>
            )}
          </div>
        )}
      </Two>
    </>
  )
}

/** The last 30 days in numbers, as far back as the list was read. */
function Counted({
  events,
  now,
  whole,
}: {
  events: Activity['events']
  now: number
  whole: boolean
}) {
  const days = eachDay(events, now, whole)
  const from = now / 1000 - DAYS * 86_400
  const month = events.filter((e) => e.at >= from)
  const n = (is: (e: Activity['events'][number]) => boolean) => month.filter(is).length
  const lines: [string, number][] = [
    ['Updates', n((e) => e.kind === 'update' && e.went === 'done')],
    ['New versions of your apps', n((e) => e.kind === 'deploy' && e.went === 'done')],
    ['Failed', n((e) => e.went === 'failed')],
    ['Restarts', n((e) => e.kind === 'restart')],
    ['Changed settings', n((e) => e.kind === 'settings')],
  ]
  const oldest = events.at(-1)?.at ?? 0
  const cut = !whole && oldest > from
  const total = month.length
  return (
    <>
      <Part
        title={`Last ${String(DAYS)} days`}
        place="home/lately#Counted"
        {...(cut ? { aside: `Since ${dateOf(oldest, now)}` } : {})}
      >
        <Lines label={`Last ${String(DAYS)} days`}>
          {lines.map(([name, count]) => (
            <Line key={name} name={name}>
              {num(count)}
            </Line>
          ))}
        </Lines>
      </Part>
      <Part title="Each day" place="home/lately#Each day">
        <div className="mt-4">
          <Columns
            values={days}
            label={`${String(total)} things on the last ${String(DAYS)} days, the most on one day ${String(Math.max(...days.map((d) => d ?? 0)))}`}
          />
          <Axis
            at={[
              dateOf(now / 1000 - (DAYS - 1) * 86_400, now),
              dateOf(now / 1000 - (DAYS / 2) * 86_400, now),
              'Today',
            ]}
          />
        </div>
      </Part>
    </>
  )
}

function Coming(): ReactNode {
  return (
    <div role="status" aria-label="Reading" className="pt-14">
      <Two
        beside={
          <div className="grid gap-4">
            <Open w={96} h={12} />
            <Open w="100%" h={120} />
          </div>
        }
      >
        {[3, 2].map((n) => (
          <div key={n}>
            <Open w={72} h={12} />
            <ul className={ROWS}>
              {Array.from({ length: n }, (_, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: they are all the same.
                <li key={i} className={ROW}>
                  <Open w={32} h={32} />
                  <Open w={210} h={24} />
                  <Open w={36} h={12} />
                </li>
              ))}
            </ul>
          </div>
        ))}
      </Two>
    </div>
  )
}
