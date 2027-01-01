import { ownPart, useLong } from '../../components/service/changed'
import { serviceTo } from '../../components/shell/open'
import type { Happened, Owner } from '../../host/controller/generated'
import { called } from '../../lib/called'
import { cn } from '../../lib/cn'
import { whatOf, whenOf, whoSaid } from '../../lib/home'
import { Words } from '../happened/bits'
import { All, LINES, Part } from '../part'
import { SoonLines } from './soon'

/** Which of its parts it was, and who asked, where the words do not say so already. */
const of = (e: Happened, whole: string): string =>
  [
    e.about
      .map((a) => called(a.name))
      .filter((n) => n !== whole)
      .join(', '),
    e.who === null ? '' : `by ${whoSaid(e.who.name)}`,
    e.why ?? '',
  ]
    .filter((x) => x !== '')
    .join(', ')

/** What happened to it: all that is known, or the last few with the way to the rest. */
export function LookPast({
  owner,
  containers,
  all,
}: {
  owner: Owner
  /** Only what is about these, where its module holds others too. */
  containers: readonly string[] | null
  /** The service whose other page has all of it. */
  all?: string
}) {
  const { value, failed } = useLong()
  const now = Date.now()
  const mine = value?.events
    .flatMap((e) => ownPart(e, owner, containers) ?? [])
    .slice(0, all === undefined ? undefined : 4)
  return (
    <Part
      title="What happened"
      place="service#what-happened"
      {...(all === undefined ? {} : { aside: <All to={serviceTo(all, 'changed')}>All of it</All> })}
    >
      <ul className={cn(LINES, 'text-ui')}>
        {mine === undefined ? (
          failed ? (
            <Words>This could not be read.</Words>
          ) : (
            <SoonLines n={3} />
          )
        ) : mine.length === 0 ? (
          <Words>Nothing lately.</Words>
        ) : (
          mine.map((e) => {
            const more = of(e, owner.name)
            return (
              <li
                key={`${e.kind} ${String(e.at)} ${e.id ?? ''}`}
                className="flex min-h-10 items-center justify-between gap-4 py-1.5 max-rail:min-h-[46px]"
              >
                <span className="min-w-0 [overflow-wrap:anywhere]">
                  <span className={e.went === 'failed' ? 'font-medium text-bad' : undefined}>
                    {whatOf(e)}
                  </span>
                  {more !== '' && <span className="text-muted-foreground">{`, ${more}`}</span>}
                </span>
                <span className="flex-none text-muted-foreground">{whenOf(e.at, now)}</span>
              </li>
            )
          })
        )}
      </ul>
    </Part>
  )
}
