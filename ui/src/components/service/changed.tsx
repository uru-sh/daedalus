import type { Happened, Owner } from '../../host/controller/generated'
import { cn } from '../../lib/cn'
import type { UpdateRow } from '../../lib/dashboard/update-rows'
import { numberOf, shortOf } from '../../lib/updates'
import type { UpdatesData } from '../../modules/system/data/updates'
import { fetchActivity } from '../../server/runs'
import { ImageRow } from '../image-row'
import { live } from '../live'
import { TABLE } from '../table'
import { Section } from '../viz'

/** The last two hundred things that happened: a service's own are picked from it. */
export const useLong = live(() => fetchActivity({ data: { limit: 200 } }), 60_000)

/** The versions a service runs, each with what is newer, its notes and the way to update it. */
export function Versions({ d, containers }: { d: UpdatesData; containers: readonly string[] }) {
  const mine = versionsOf(d, containers)
  if (mine.length === 0) return null
  return (
    <Section title={mine.length === 1 ? 'Version' : 'Versions'}>
      <ul data-version className={cn(TABLE, 'border-line border-y')}>
        {mine.map((r) => (
          <ImageRow key={r.container} r={r} status={d.status} table="row" />
        ))}
      </ul>
    </Section>
  )
}

/** What one of them runs, and what is newer, as words. */
export function versionWords(r: UpdateRow, containers: readonly string[]) {
  const next = r.verdict === 'newer-tag' ? r.freshness?.newerTag : r.freshness?.remoteVersion
  // What the server builds itself has the number of what it is built on.
  const base = r.image?.split('/').at(-1)?.split(':')[0] ?? ''
  const onBase = r.running.version === null && base !== '' && !containers.includes(base)
  return {
    /** What it is built on, where the number is that one's. */
    base: onBase ? base : null,
    runs: onBase ? numberOf(r.tag ?? '') : shortOf(r.running.version ?? r.tag ?? 'No number'),
    newer: r.verdict === 'newer-tag' || r.verdict === 'tag-moved',
    next: next == null ? null : shortOf(next),
    newest: r.verdict === 'current',
  }
}

export function versionsOf(d: UpdatesData, containers: readonly string[]): UpdateRow[] {
  const mine = (k: string) => containers.includes(k.slice(2))
  // What it is built from belongs to it as its containers do. A group may hold
  // the parts of others: then only what carries its name.
  const keys = new Set(
    d.groups.flatMap((g) => {
      const run = g.members.filter((k) => k.startsWith('c:'))
      return run.length > 0 && run.every(mine) ? g.members : []
    }),
  )
  return [
    ...d.rows.filter((r) => containers.includes(r.container)),
    ...d.manual.filter(
      (r) =>
        keys.has(`m:${r.container}`) ||
        containers.some((c) => `-${r.container}-`.includes(`-${c}-`)),
    ),
  ].sort((a, b) => rank(a.container, containers) - rank(b.container, containers))
}

/** Its own first, then what stands beside it: the shorter name is the thing itself. */
const rank = (name: string, containers: readonly string[]): number =>
  name.length + (containers.includes(name) ? 0 : 100) + (/netns|status/.test(name) ? 200 : 0)

/** What of it is about this one: of an update of five, its own. Null when nothing is. */
export function ownPart(
  e: Happened,
  owner: Owner,
  containers: readonly string[] | null,
): Happened | null {
  const about = e.about.filter(
    (a) =>
      (a.owner?.kind === owner.kind &&
        a.owner.id === owner.id &&
        (containers === null || containers.some((c) => a.name.includes(c)))) ||
      containers?.includes(a.name),
  )
  return about.length === 0 ? null : { ...e, about }
}
