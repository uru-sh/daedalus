import { Link } from '@tanstack/react-router'
import { lazy, type ReactNode, Suspense, useRef } from 'react'
import { useModules } from '../components/tab-status'
import { useWait } from '../components/together'
import { Button } from '../components/ui/button'
import type { Verdict } from '../host/controller/generated'
import { useLink } from '../lib/client/link'
import { cn } from '../lib/cn'
import { concernTo } from '../lib/home'
import type { Tile } from '../lib/home-tiles'
import { FaceOf } from './face'
import { type Computer, fault, many, tally } from './facts'
import { Computers } from './home-computers'
import { Apps, Lately, Load, Playing } from './home-parts'
import { All, LEADS, LINES, Open, Part } from './part'
import { useComputers, useTiles, useVerdict, useWaiting } from './reads'

// Home in the new look: the picture, one sentence of how everything is, what needs the person, their
// apps, the computers and what happened.

const Picture = lazy(() => import('./scene').then((m) => ({ default: m.Picture })))

export function LookHome() {
  const modules = useModules()
  const { at } = useLink()
  const { value: verdict, failed } = useVerdict()
  const { computers, failed: unknown } = useComputers()
  const { tiles } = useTiles(modules)
  const head = useRef<HTMLDivElement>(null)
  const away = at === 'away'
  const concerns = verdict?.home.concerns ?? []
  const wrong = concerns.length > 0 || away
  return (
    <div data-home="" className="relative" data-wrong={wrong}>
      <Suspense fallback={null}>
        <Picture computers={computers} wrong={wrong} keep={head} />
      </Suspense>
      <header
        className={cn(
          'pointer-events-none relative min-h-[400px] max-rail:min-h-[346px]',
          wrong && 'max-rail:min-h-[390px]',
        )}
      >
        <div ref={head} className="pointer-events-auto inline-block max-w-[34rem]">
          <h1
            data-page-title
            className="m-0 text-[56px] leading-[60px] max-rail:text-[44px] max-rail:leading-12"
          >
            Home
          </h1>
          <How {...{ verdict, failed, away, tiles, computers }} />
        </div>
      </header>
      <div className="relative max-w-[1400px]">
        {verdict !== null && concerns.length > 0 && <Needs verdict={verdict} />}
        <Apps />
        {!away && <Playing />}
        <div className="mt-8 grid grid-cols-[336px_minmax(0,1fr)_336px] gap-12 max-[77.5rem]:grid-cols-2 max-[77.5rem]:gap-x-10 max-[77.5rem]:gap-y-9 max-rail:grid-cols-1 max-rail:gap-y-[30px]">
          <Computers computers={computers} failed={unknown} />
          <Load />
          <Lately />
        </div>
      </div>
    </div>
  )
}

/** One line for each thing that is wrong; else how many apps run, and what waits. */
function How({
  verdict,
  failed,
  away,
  tiles,
}: {
  verdict: Verdict | null
  failed: boolean
  away: boolean
  tiles: readonly Tile[] | null
  computers: readonly Computer[] | null
}) {
  const { value: waiting } = useWaiting()
  const LINE = 'mt-3 mb-0 text-[16px] leading-6'
  const soon = (verdict === null && !failed) || tiles === null
  useWait(soon)
  if (away)
    return (
      <p className={LINE} data-verdict="away">
        <b className="font-medium text-bad">Your home does not answer.</b>
        <br />
        <span className="text-muted-foreground">
          This is how it was last. It is asked again by itself.
        </span>
      </p>
    )
  if (verdict === null && failed)
    return <p className={LINE}>How everything is could not be read now.</p>
  if (soon || verdict === null || tiles === null)
    return (
      <div role="status" aria-label="Looking" className="mt-[18px] grid gap-[10px]">
        <Open w={176} h={12} />
        <Open w={148} h={12} />
      </div>
    )
  const { running, down } = tally(tiles)
  const { concerns } = verdict.home
  const things = waiting?.things ?? []
  const updates = things.find((t) => t.kind === 'updates')
  const ready = updates?.count ?? 0

  if (concerns.length > 0)
    return (
      <p className={LINE} data-verdict={verdict.home.status}>
        {concerns.slice(0, 3).map((c) => (
          <b key={`${c.kind} ${c.name}`} className="block font-medium text-bad">
            {fault(c)}
          </b>
        ))}
        <span className="text-muted-foreground max-rail:hidden">
          {concerns.length > 3
            ? `${String(concerns.length - 3)} more need you.`
            : `${many(running, 'app is', down > 0 ? 'other apps are' : 'apps are')} running.`}
        </span>
      </p>
    )
  return (
    <p className={LINE} data-verdict={verdict.home.status}>
      {verdict.home.status === 'working'
        ? verdict.home.says
        : running === 0
          ? 'No app is running yet.'
          : `${many(running, 'app is', 'apps are')} running.`}
      <br />
      <span className="text-muted-foreground">
        {ready > 0 && <Waits to="updates">{many(ready, 'update is', 'updates are')} ready.</Waits>}
        {/* The rest is counted in the menu, under Waiting. */}
        {ready === 0 && things.length > 0 && (
          <Waits to="waiting">{many(things.length, 'thing waits', 'things wait')} for you.</Waits>
        )}
        {things.length === 0 && 'Nothing waits for you.'}
      </span>
    </p>
  )
}

/** Quiet words that lead to where it is done. */
const Waits = ({ to, children }: { to: 'updates' | 'waiting'; children: ReactNode }) => {
  const className = 'whitespace-nowrap text-muted-foreground no-underline hover:text-foreground'
  return to === 'updates' ? (
    <Link to="/computers/home/$page" params={{ page: 'updated' }} className={className}>
      {children}
    </Link>
  ) : (
    <Link to="/waiting" className={className}>
      {children}
    </Link>
  )
}

/** What needs somebody: each with why, and the one page where it is mended. */
function Needs({ verdict }: { verdict: Verdict }) {
  const modules = useModules()
  return (
    <Part
      title="Needs you"
      place="home#How everything is"
      aside={<All to={{ to: '/problems' }}>All alerts</All>}
      className="mb-[34px]"
    >
      <ul className={LINES}>
        {verdict.home.concerns.map((c, i) => {
          const { to, label } = concernTo(c, verdict, modules)
          return (
            <li
              key={`${c.kind} ${c.name}`}
              data-problem={c.status}
              className="grid min-h-[72px] grid-cols-[32px_minmax(0,1fr)_auto] items-center gap-x-[18px] py-2.5 max-rail:grid-cols-[32px_minmax(0,1fr)] max-rail:gap-y-3 max-rail:py-3.5"
            >
              <FaceOf concern={c} />
              <span className="min-w-0">
                <b
                  className={cn(
                    LEADS,
                    'block font-medium text-[15px] leading-5 [overflow-wrap:anywhere]',
                  )}
                >
                  {c.name}
                </b>
                <span className="block text-muted-foreground text-ui">{c.says}</span>
              </span>
              {/* One gold button on a page: what is worst is first. */}
              <Button
                asChild
                variant={i === 0 ? 'default' : 'outline'}
                className="max-rail:col-start-2"
              >
                <Link {...to}>{label}</Link>
              </Button>
            </li>
          )
        })}
      </ul>
    </Part>
  )
}
