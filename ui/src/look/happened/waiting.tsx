import { Link, type NavigateOptions } from '@tanstack/react-router'
import { useState } from 'react'
import { showChanges } from '../../components/change-lines'
import { GuardedAwait } from '../../components/error'
import { PlaceHead } from '../../components/place-head'
import { useNow } from '../../components/poll'
import { useModules } from '../../components/tab-status'
import { Button } from '../../components/ui/button'
import type { Ending, EndingList, Waiting, WaitingKind } from '../../host/controller/generated'
import { lineOf, ownerTo, plainNames, told, WAITS, waitingAbout, whenOf } from '../../lib/home'
import { allPages } from '../../lib/places'
import { ComputerPicture, type IconName } from '../dots'
import { OwnerPicture, Small } from '../face'
import { many } from '../facts'
import { ALL, All, LEADS, Open, Part, Unread } from '../part'
import { useActivity, useWaiting } from '../reads'
import { Line, Lines, Nothing, ROW, ROWS, Two, Words } from './bits'
import { dateOf, left } from './words'

// Waiting in the new look: what needs a yes, by how soon, each with the one place to give it. Beside
// it what needs none: what renews alone, and what somebody said yes to last.

const TITLE: Partial<Record<string, string>> = { 'Next restart': 'At the next restart' }

export function LookWaiting({ dates }: { dates: Promise<EndingList> }) {
  const { value, failed } = useWaiting()
  const things = value?.things ?? []
  return (
    <>
      <PlaceHead page="/waiting">
        {value !== null &&
          (things.length === 0
            ? 'Nothing waits for you.'
            : `${many(things.length, 'thing waits', 'things wait')} for a yes from you.`)}
      </PlaceHead>
      <Two
        beside={
          <>
            <GuardedAwait resetKey="waiting" slot="dates" promise={dates} fallback={null}>
              {(d) => <Renews dates={d.dates.filter((e) => e.byItself === true)} />}
            </GuardedAwait>
            <Said />
          </>
        }
      >
        {value === null &&
          (failed ? (
            <Unread again={() => void useWaiting.again()} />
          ) : (
            <ul className={ROWS} aria-label="Reading">
              {[0, 1, 2].map((i) => (
                <li key={i} className={ROW}>
                  <Open w={32} h={32} />
                  <Open w={260} h={24} />
                  <Open w={72} h={30} />
                </li>
              ))}
            </ul>
          ))}
        {value !== null && things.length === 0 && value.unread.length === 0 && (
          <Nothing title="All done">
            When an update asks you something, a computer wants to join, or a login ends, it is
            listed here.
          </Nothing>
        )}
        {WAITS.map(({ title, kinds }) => {
          const here = things.filter((w) => kinds.includes(w.kind))
          return (
            here.length > 0 && (
              <Part key={title} title={TITLE[title] ?? title} place={`home/waiting#${title}`}>
                <ul className={ROWS}>
                  {here.map((w) => (
                    <Waits key={`${w.kind} ${w.name} ${w.id ?? ''}`} w={w} />
                  ))}
                </ul>
              </Part>
            )
          )
        })}
        {value !== null && value.unread.length > 0 && (
          <p className="m-0 text-muted-foreground text-ui">
            Not all of it could be read now, so something may be missing here.
          </p>
        )}
      </Two>
    </>
  )
}

const ICON: Record<WaitingKind, IconName> = {
  restart: 'updates',
  computer: 'computers',
  updates: 'updates',
  changes: 'settings',
  ends: 'key',
  setup: 'check',
}
const Picture = ({ w }: { w: Waiting }) =>
  w.kind === 'restart' || w.kind === 'computer' ? (
    <ComputerPicture kind={w.kind === 'restart' ? 'server' : 'pc'} />
  ) : w.owner !== null && w.owner.kind !== 'os' && w.kind !== 'updates' ? (
    <OwnerPicture owner={w.owner} />
  ) : (
    <Small name={ICON[w.kind]} />
  )

/** Its name as a sentence begins, and all that is known of it. */
function words(w: Waiting, is: string): { name: string; says: string[] } {
  switch (w.kind) {
    case 'restart':
      return { name: w.name, says: [is] }
    case 'computer':
      return { name: `${w.name} asks to join`, says: [is] }
    case 'updates':
      return {
        name: many(w.count ?? w.names.length, 'update', 'updates'),
        says: [w.names.length === 0 ? w.says : w.names.join(', '), is],
      }
    case 'changes':
      return { name: w.says, says: [is] }
    case 'ends':
      return { name: w.name, says: [w.says, w.stops ?? is] }
    case 'setup':
      return { name: w.name, says: [w.says, is] }
  }
}

function Waits({ w }: { w: Waiting }) {
  const modules = useModules()
  const now = useNow(false) ?? Date.now()
  const about = waitingAbout(w, modules)
  const { name, says } = words(w, about.is)
  return (
    <li
      data-row=""
      className={`${ROW} max-rail:grid-cols-[32px_minmax(0,1fr)] max-rail:gap-y-3 max-rail:py-3.5`}
    >
      <Picture w={w} />
      <span className="min-w-0">
        <b className="block font-medium [overflow-wrap:anywhere]">{name}</b>
        <span className="block text-pretty text-muted-foreground [overflow-wrap:anywhere]">
          {says.map((s) => (/[.!?]$/.test(s) ? s : `${s}.`)).join(' ')}
          {w.endsAt !== null && (
            <span className="whitespace-nowrap text-foreground">
              {' '}
              {dateOf(w.endsAt, now)}, {left(w.endsAt, now)}
            </span>
          )}
        </span>
      </span>
      {w.kind === 'changes' ? (
        <Button variant="outline" size="sm" className={PRESS} onClick={showChanges}>
          {about.act}
        </Button>
      ) : (
        about.to !== null && (
          <Button asChild variant="outline" size="sm" className={PRESS}>
            <Link {...about.to}>{about.act}</Link>
          </Button>
        )
      )}
    </li>
  )
}
const PRESS = 'max-rail:col-start-2 max-rail:justify-self-start'

const KIND = { domain: 'Domain', certificate: 'Certificate', key: 'Key', vpn: 'VPN' }
const FEW = 6

function Renews({ dates }: { dates: readonly Ending[] }) {
  const modules = useModules()
  const now = useNow(false) ?? Date.now()
  const [all, setAll] = useState(false)
  if (dates.length === 0) return null
  const page = (key: string): NavigateOptions | null =>
    allPages(modules).find((p) => p.key === key)?.to ?? null
  const cut = dates.length > FEW + 1
  return (
    <Part
      title="Renews by itself"
      place="home/waiting#Renews by itself"
      {...(cut
        ? {
            aside: (
              <button
                type="button"
                aria-expanded={all}
                className={ALL}
                onClick={() => setAll(!all)}
              >
                {all ? 'Fewer' : `All ${String(dates.length)}`}
              </button>
            ),
          }
        : {})}
    >
      <Lines label="Renews by itself">
        {(cut && !all ? dates.slice(0, FEW) : dates).map((e) => {
          const to =
            e.kind === 'domain'
              ? page('network/dns')
              : e.kind === 'certificate'
                ? page('network/proxy')
                : ownerTo(e.owner, modules)
          const name = plainNames(e.name)
          return (
            <Line
              key={`${e.kind} ${e.name}`}
              name={
                <>
                  {to === null ? (
                    <span className="text-foreground">{name}</span>
                  ) : (
                    <Link {...to} className={`${LEADS} hover:underline`}>
                      {name}
                    </Link>
                  )}
                  <span className="block text-note">
                    {e.note === null ? KIND[e.kind] : `${KIND[e.kind]}, ${e.note}`}
                  </span>
                </>
              }
            >
              <span className="whitespace-nowrap">
                {e.endsAt === null ? 'No date' : dateOf(e.endsAt, now)}
              </span>
            </Line>
          )
        })}
        <Words>One that did not is listed under Ends soon, 21 days before it ends.</Words>
      </Lines>
    </Part>
  )
}

/** What a person asked for last. */
function Said() {
  const modules = useModules()
  const { value } = useActivity()
  const now = useNow(false) ?? Date.now()
  const said = told(value?.events ?? [])
    .filter((e) => e.who?.kind === 'person' && e.went === 'done')
    .slice(0, 3)
  if (said.length === 0) return null
  return (
    <Part
      title="You said yes to"
      place="home/waiting#Said"
      aside={<All to={{ to: '/lately' }}>All of it</All>}
    >
      <Lines label="You said yes to">
        {said.map((e) => {
          const { name, what } = lineOf(e, modules)
          return (
            <Line key={`${e.kind} ${String(e.at)}`} name={`${name}: ${what.toLowerCase()}`}>
              <span className="whitespace-nowrap">{whenOf(e.at, now)}</span>
            </Line>
          )
        })}
      </Lines>
    </Part>
  )
}
