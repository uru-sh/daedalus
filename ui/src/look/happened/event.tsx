import { Link } from '@tanstack/react-router'
import { ChevronRight } from 'lucide-react'
import { useModules } from '../../components/tab-status'
import type { Happened } from '../../host/controller/generated'
import { cn } from '../../lib/cn'
import { askedBy, faceOf, happenedTo, lineOf, serviceNamed, timeOf } from '../../lib/home'
import type { ModuleManifest } from '../../lib/modules/manifest'
import { shortOf } from '../../lib/updates'
import { type ComputerKind, ComputerPicture } from '../dots'
import { HAPPENED, OwnerPicture, Small } from '../face'
import { LEADS } from '../part'
import { ROW } from './bits'

// One thing that happened: what it was about, what of it, why it failed, who asked and when. The
// whole line leads to it.

const dot = (s: string) => (/[.!?]$/.test(s) ? s : `${s}.`)
const big = (s: string) => s.replace(/^\p{Ll}/u, (c) => c.toUpperCase())
const whoOf = (e: Happened) => (e.who === null ? 'By itself' : `Asked by ${big(askedBy(e.who))}`)

/** What moved, from which version to which, where more than one did or the line does not say it. */
const moved = (e: Happened, modules: readonly ModuleManifest[]) =>
  e.about.map((a) => ({
    name: serviceNamed(a, modules),
    was: a.from === null ? null : shortOf(a.from),
    now: a.to === null ? null : shortOf(a.to),
  }))

/** All the words of a line, to find in. */
export const wordsOf = (e: Happened, modules: readonly ModuleManifest[]): string => {
  const { name, what } = lineOf(e, modules)
  const parts = moved(e, modules).flatMap((m) => [m.name, m.was, m.now])
  return [name, what, e.why, whoOf(e), ...parts].filter((w) => w !== null).join(' ')
}

const kindOfName = (name: string): ComputerKind | null =>
  /ipad|tablet/i.test(name)
    ? 'tablet'
    : /watch/i.test(name)
      ? 'watch'
      : /phone/i.test(name)
        ? 'phone'
        : /book|laptop/i.test(name)
          ? 'laptop'
          : null

function Picture({ e, name }: { e: Happened; name: string }) {
  const owner = faceOf(e.about[0], useModules())
  if (e.kind === 'computer') return <ComputerPicture kind={kindOfName(name) ?? 'pc'} />
  if (e.kind === 'restart' && e.about.length === 0) return <ComputerPicture kind="server" />
  return owner === null || owner.kind === 'os' ? (
    <Small name={HAPPENED[e.kind]} />
  ) : (
    <OwnerPicture owner={owner} />
  )
}

export function EventRow({ e }: { e: Happened }) {
  const modules = useModules()
  const { name, what } = lineOf(e, modules)
  const to = happenedTo(e, modules)
  const parts = moved(e, modules)
  const [one] = parts
  const from =
    parts.length === 1 && e.kind === 'update' && one?.was != null && one.was !== one.now
      ? ` from ${one.was}`
      : ''
  const inner = (
    <>
      <Picture e={e} name={name} />
      <span className="min-w-0">
        <b className="block font-medium [overflow-wrap:anywhere]">{name}</b>
        <span className="block text-pretty text-muted-foreground [overflow-wrap:anywhere]">
          {e.went === 'failed' ? (
            <span className="text-bad">{dot(what)}</span>
          ) : (
            dot(`${what}${from}`)
          )}{' '}
          {e.why !== null && `${dot(big(e.why))} `}
          <span className="whitespace-nowrap">{whoOf(e)}</span>
        </span>
      </span>
      <span className="flex items-center gap-3.5 text-muted-foreground max-rail:gap-2">
        {e.went === 'going' ? 'Now' : timeOf(e.at)}
        {to !== null && <ChevronRight aria-hidden="true" className="-mr-1 size-4" />}
      </span>
    </>
  )
  return (
    <li>
      {to === null ? (
        <div className={ROW}>{inner}</div>
      ) : (
        <Link {...to} activeProps={{}} className={cn(LEADS, ROW, 'hover:[&_b]:underline')}>
          {inner}
        </Link>
      )}
      {parts.length > 1 && (
        <dl className="m-0 mb-3.5 ml-[50px] grid grid-cols-[fit-content(60%)_minmax(0,1fr)] gap-x-[22px] gap-y-[3px] text-note max-rail:ml-[46px]">
          {parts.map((p) => (
            <div key={`${p.name} ${p.now ?? ''}`} className="contents">
              <dt className="[overflow-wrap:anywhere]">{p.name}</dt>
              <dd className="m-0 text-muted-foreground [overflow-wrap:anywhere]">
                {p.now === null ? '' : p.was === null ? p.now : `${p.was} to ${p.now}`}
              </dd>
            </div>
          ))}
        </dl>
      )}
    </li>
  )
}
