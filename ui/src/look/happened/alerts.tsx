import { Link } from '@tanstack/react-router'
import { PlaceHead } from '../../components/place-head'
import { useModules } from '../../components/tab-status'
import { TabBar } from '../../components/tabs'
import { Button } from '../../components/ui/button'
import type { Concern, Verdict } from '../../host/controller/generated'
import { called } from '../../lib/called'
import { cn } from '../../lib/cn'
import { concernTo, ownerTo, UNREAD } from '../../lib/home'
import { allPages, type Page } from '../../lib/places'
import { FaceOf } from '../face'
import { many } from '../facts'
import { LEADS, LINES, Open, Part, Unread } from '../part'
import { useComputers, useVerdict } from '../reads'
import { Lines, Two, Words } from './bits'
import { ALERTS_PAGE, Watched, Where, watching } from './watched'

// Alerts in the new look: what is wrong now with the way to mend it, what is watched, where it tells
// somebody, and what it does not tell on purpose.

/** The pages of the same thing, by their key on the map. */
const PAGES: readonly (readonly [key: string, label: string])[] = [
  [ALERTS_PAGE, 'Before'],
  [watching('probes'), 'Open or not'],
  ['communications/relay', 'Mail'],
  [watching('metrics'), 'Measurements'],
]

export function LookAlerts() {
  const modules = useModules()
  const { value, failed } = useVerdict()
  const pages = allPages(modules)
  const others = PAGES.flatMap(([key, label]) => {
    const page: Page | undefined = pages.find((p) => p.key === key && p.off !== true)
    return page === undefined ? [] : [{ id: key, label, to: page.to }]
  })
  const concerns = value?.home.concerns ?? []
  return (
    <>
      <PlaceHead page="/problems">
        {value === null && !failed && <Open w={150} h={12} className="my-[5px]" />}
        {value !== null &&
          (concerns.length > 0 ? (
            <b className="font-medium text-bad">
              {many(concerns.length, 'thing is wrong', 'things are wrong')}.
            </b>
          ) : value.home.status === 'fine' ? (
            'Nothing is wrong.'
          ) : (
            value.home.says
          ))}
      </PlaceHead>
      {others.length > 0 && (
        <TabBar
          tabs={[{ id: 'now', label: 'Now' }, ...others.map(({ id, label }) => ({ id, label }))]}
          active="now"
          linkTo={(id) => others.find((o) => o.id === id)?.to ?? { to: '/problems' }}
        />
      )}
      {value === null && failed && (
        <div className="mb-[38px]">
          <Unread again={() => void useVerdict.again()} />
        </div>
      )}
      {value === null && !failed && (
        <div role="status" aria-label="Looking" className="mb-[38px] grid gap-4">
          <Open w={96} h={12} />
          <Open w="100%" h={48} />
        </div>
      )}
      {value !== null && concerns.length > 0 && <Wrong verdict={value} />}
      <Rest value={value} />
    </>
  )
}

/** What is wrong, the worst first: its picture, why, and the one page where it is mended. */
function Wrong({ verdict }: { verdict: Verdict }) {
  const modules = useModules()
  return (
    <Part title="Wrong now" place="home/problems#Now" className="mb-[38px]">
      <ul className={LINES}>
        {verdict.home.concerns.map((c: Concern, i) => {
          const { to, label } = concernTo(c, verdict, modules)
          return (
            <li
              key={`${c.kind} ${c.name}`}
              data-problem={c.status}
              className="grid min-h-[72px] grid-cols-[32px_minmax(0,1fr)_auto] items-center gap-x-[18px] py-2.5 max-rail:grid-cols-[32px_minmax(0,1fr)] max-rail:gap-y-3 max-rail:py-3.5"
            >
              <FaceOf concern={c} />
              <span className="min-w-0">
                <b className="block font-medium text-[15px] leading-5 [overflow-wrap:anywhere]">
                  {c.name}
                </b>
                <span className="block text-muted-foreground text-ui [overflow-wrap:anywhere]">
                  {c.says}
                </span>
              </span>
              <Button
                asChild
                variant={i === 0 ? 'default' : 'outline'}
                className="max-rail:col-start-2 max-rail:justify-self-start"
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

function Rest({ value }: { value: Verdict | null }) {
  const modules = useModules()
  const { computers } = useComputers()
  const asleep = (computers ?? []).filter((c) => c.says === 'Asleep').map((c) => c.name)
  const watched = allPages(modules).some((p) => p.key === ALERTS_PAGE && p.off !== true)
  const unread = value?.home.unread ?? []
  const muted = value?.home.muted ?? []
  const beside = (
    <>
      {watched && <Where />}
      {muted.length > 0 && (
        <Part title="Quiet on purpose" place="home/problems#Muted on purpose">
          <ul className={cn(LINES, 'text-note')}>
            {muted.map((m) => {
              const to = ownerTo(m.owner, modules)
              const name = m.name.includes(' ') ? m.name : called(m.name)
              return (
                <li key={m.name} className="py-2">
                  {to === null ? (
                    <span className="text-ui">{name}</span>
                  ) : (
                    <Link {...to} className={cn(LEADS, 'text-ui hover:underline')}>
                      {name}
                    </Link>
                  )}
                  <span className="block text-muted-foreground">{m.says}</span>
                </li>
              )
            })}
            <Words>They send no mail.</Words>
          </ul>
        </Part>
      )}
      {(unread.length > 0 || asleep.length > 0) && (
        <Part title="Not looked at now" place="home/problems#Not read">
          <Lines label="Not looked at now">
            {unread.length > 0 && (
              <Words>
                <b className="font-medium text-foreground">
                  {big(unread.map((u) => UNREAD[u]).join(', '))}.
                </b>{' '}
                Something may be wrong there that does not show here.
              </Words>
            )}
            {asleep.length > 0 && (
              <Words>
                <b className="font-medium text-foreground">
                  {asleep.join(' and ')} {asleep.length === 1 ? 'is' : 'are'} asleep.
                </b>{' '}
                Something could be wrong there that does not show here.
              </Words>
            )}
          </Lines>
        </Part>
      )}
    </>
  )
  // Without what watches there is one column: nothing stands beside an empty one.
  return watched ? (
    <Two beside={beside}>
      <Watched />
    </Two>
  ) : (
    <div className="grid max-w-[44rem] gap-y-9">{beside}</div>
  )
}
const big = (s: string) => s.replace(/^\p{Ll}/u, (c) => c.toUpperCase())
