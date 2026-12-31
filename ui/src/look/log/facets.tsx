import { type ReactNode, useState } from 'react'
import { Face } from '../../components/home/rows'
import { pictured, useWho } from '../../components/log/who'
import { cn } from '../../lib/cn'
import { compact, num } from '../../lib/format'
import { type Counts, sum } from '../../lib/log-counts'
import { LEVEL_PICKS, type LevelPick, type Pick1, type Told, tally } from '../../lib/log-lines'
import type { LogSource, Stream } from '../../lib/log-source'

const MANY = 9
/** Whole, while it fits beside the name. */
const count = (n: number): string => (n < 100_000 ? num(n) : compact(n))
export const ANSWERS: Record<string, string> = {
  '1xx': 'Goes on',
  '2xx': 'Fine',
  '3xx': 'Moved',
  '4xx': 'Refused',
  '5xx': 'Failed',
}

/** What there is to choose from, left of the lines: a press shows only that, a second one all again. */
export function LookFacets({
  counts,
  rows,
  levels,
  onLevels,
  source,
  onSource,
  picks,
  onPicks,
}: {
  counts: Counts | null
  rows: readonly Told[]
  levels: readonly LevelPick[]
  onLevels: (levels: LevelPick[]) => void
  source: LogSource
  onSource?: ((source: Stream) => void) | undefined
  picks: readonly Pick1[]
  onPicks: (picks: Pick1[]) => void
}) {
  const who = useWho()
  const [all, setAll] = useState(false)
  const from = onSource === undefined || !('home' in source) ? [] : (counts?.sources ?? [])
  const has = (key: string, value: string) =>
    picks.some((p) => !p.not && p.key === key && p.value === value)
  const flip = (key: string, value: string) =>
    onPicks(
      has(key, value)
        ? picks.filter((p) => p.not || p.key !== key || p.value !== value)
        : [...picks, { key, value, not: false }],
    )
  const local = (key: string, title: string, words?: Record<string, string>) => {
    const found = tally(rows, key)
    for (const p of picks)
      if (!p.not && p.key === key && !found.some(([v]) => v === p.value)) found.push([p.value, 0])
    if (found.length === 0) return null
    if (words !== undefined) found.sort(([a], [b]) => a.localeCompare(b))
    return (
      <Group title={title} note="In the lines that are here">
        {found.slice(0, 6).map(([v, n]) => (
          <Choice key={v} on={has(key, v)} n={n} onClick={() => flip(key, v)}>
            {words?.[v] === undefined ? v : `${words[v]}, ${v}`}
          </Choice>
        ))}
      </Group>
    )
  }
  return (
    <div className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-[22px]">
      {counts !== null &&
        (levels.length > 0 || Object.values(counts.levels).some((n) => sum(n) > 0)) && (
          <Group title="Level">
            {LEVEL_PICKS.map((l) => {
              const n = sum(counts.levels[l.id])
              const on = levels.includes(l.id)
              if (n === 0 && !on) return null
              return (
                <Choice
                  key={l.id}
                  on={on}
                  n={n}
                  red={l.id === 'error'}
                  onClick={() =>
                    onLevels(on ? levels.filter((x) => x !== l.id) : [...levels, l.id])
                  }
                >
                  {l.label}
                </Choice>
              )
            })}
            {levels.length === 0 && sum(counts.levels.other) > 0 && (
              <li className="flex min-h-7 items-center justify-between gap-2 text-muted-foreground max-rail:min-h-11">
                <span>Says no level</span>
                <span className="tabular-nums">{count(sum(counts.levels.other))}</span>
              </li>
            )}
          </Group>
        )}
      {from.length > 0 && (
        <Group title="From">
          {(all ? from : from.slice(0, MANY)).map((s) => {
            const o = who(s.source)
            return (
              <Choice
                key={JSON.stringify(s.source)}
                on={false}
                n={s.lines}
                errors={s.errors}
                onClick={() => onSource?.(s.source as Stream)}
              >
                <Face owner={pictured(o, s.source)} icon={o.icon} size={20} />
                <span className="min-w-0 truncate" title={o.name}>
                  {o.name}
                </span>
              </Choice>
            )
          })}
          {!all && from.length > MANY && (
            <li>
              <button
                type="button"
                className="min-h-7 cursor-pointer border-0 bg-transparent p-0 text-foreground underline decoration-edge underline-offset-4 hover:decoration-current max-rail:min-h-11"
                onClick={() => setAll(true)}
              >
                {`${num(from.length - MANY)} more`}
              </button>
            </li>
          )}
          {(counts?.hidden ?? 0) > 0 && (
            <li className="pt-1.5 text-muted-foreground">
              {`${count(counts?.hidden ?? 0)} more lines are private and not shown here.`}
            </li>
          )}
        </Group>
      )}
      {local('answer', 'Answers', ANSWERS)}
      {local('asked', 'Asked with')}
    </div>
  )
}

const Group = ({
  title,
  note,
  children,
}: {
  title: string
  note?: string
  children: ReactNode
}) => (
  <section className="text-note">
    <h3 className="m-0 mb-1.5 font-medium text-foreground text-note" title={note}>
      {title}
    </h3>
    <ul className="m-0 list-none p-0">{children}</ul>
  </section>
)

function Choice({
  on,
  n,
  red = false,
  errors = 0,
  onClick,
  children,
}: {
  on: boolean
  n: number
  /** Its count is of what went wrong. */
  red?: boolean
  errors?: number
  onClick: () => void
  children: ReactNode
}) {
  return (
    <li>
      <button
        type="button"
        aria-pressed={on}
        onClick={onClick}
        className={cn(
          '-mx-2 flex min-h-7 w-[calc(100%+16px)] cursor-pointer items-center justify-between gap-2 rounded-md border-0 bg-transparent px-2 py-1 text-left text-muted-foreground hover:text-foreground max-rail:min-h-11',
          on && 'bg-pick text-foreground',
        )}
      >
        <span className="flex min-w-0 items-center gap-2">{children}</span>
        <span className="flex flex-none gap-2 tabular-nums">
          {errors > 0 && (
            <span className="text-bad" title={`${num(errors)} errors`}>
              {count(errors)}
            </span>
          )}
          <span className={cn(red && n > 0 && 'text-bad')}>{count(n)}</span>
        </span>
      </button>
    </li>
  )
}
