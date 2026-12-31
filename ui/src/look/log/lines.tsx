import { Fragment, memo, useMemo } from 'react'
import { Face } from '../../components/home/rows'
import { highlight } from '../../components/log/record'
import { clockAt, instantOf } from '../../components/log/times'
import { type LogOwner, pictured, useWho } from '../../components/log/who'
import { cn } from '../../lib/cn'
import { num } from '../../lib/format'
import { LEVELS } from '../../lib/log-format'
import { type Folded, type Repeat, secondsOf, type Told } from '../../lib/log-lines'
import type { LogSource } from '../../lib/log-source'
import { longDay } from '../happened/words'

// The lines, the newest first under their day: when, how bad, whose where it is not all of one, and
// what it says. On a phone what it says stands under the rest, whole.

const CLOCK = new Intl.DateTimeFormat('en-GB', {
  hourCycle: 'h23',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
})
/** "18:21:44" and ".526". */
export const clockOf = (at: number): [string, string] => [
  CLOCK.format(at * 1000),
  `.${String(Math.floor((at * 1000) % 1000)).padStart(3, '0')}`,
]
export const badOf = (r: Told): boolean => r.level === 'error' || r.level === 'fatal'

const MONO = 'font-mono text-[12.5px] leading-[18px]'
const ROW =
  '-mx-2 grid w-[calc(100%+16px)] cursor-pointer items-baseline gap-x-2.5 rounded border-0 bg-transparent px-2 py-0.5 outline-offset-0! text-left text-foreground hover:bg-pick max-rail:mx-0 max-rail:w-full max-rail:grid-cols-[auto_minmax(0,1fr)_auto] max-rail:gap-y-0.5 max-rail:rounded-none max-rail:border-line max-rail:border-t max-rail:px-0 max-rail:py-[9px]'
const ON =
  'bg-pick shadow-edge max-rail:-mx-5 max-rail:w-[calc(100%+40px)] max-rail:px-5 max-rail:shadow-none'

const Level = ({ r }: { r: Told }) => (
  <span
    className={cn(
      badOf(r)
        ? 'font-medium text-bad'
        : r.level === 'warn'
          ? 'font-medium'
          : 'text-muted-foreground',
    )}
  >
    {r.level === 'other' ? '' : LEVELS[r.level].label}
  </span>
)

export const LookLine = memo(function LookLine({
  row,
  times,
  who,
  find,
  on,
  onOpen,
}: {
  row: Told
  times: number
  who: LogOwner | null
  find: string
  on: boolean
  onOpen: (id: number) => void
}) {
  const say = find !== '' && !row.say.includes(find) ? row.line : row.say
  const [clock, ms] = clockOf(secondsOf(row.atNs))
  return (
    <li>
      <button
        type="button"
        data-row=""
        aria-pressed={on}
        onClick={() => onOpen(row.id)}
        className={cn(
          ROW,
          MONO,
          who === null
            ? 'grid-cols-[70px_56px_minmax(0,1fr)_auto] @min-[60rem]/log:grid-cols-[92px_62px_minmax(0,1fr)_auto]'
            : 'grid-cols-[70px_56px_112px_minmax(0,1fr)_auto] @min-[60rem]/log:grid-cols-[92px_62px_132px_minmax(0,1fr)_auto]',
          on && ON,
        )}
      >
        <time title={instantOf(row.atNs)} className="text-muted-foreground">
          {clock}
          <span className="@max-[60rem]/log:hidden max-rail:!inline">{ms}</span>
        </time>
        <Level r={row} />
        {who !== null && (
          <span className="flex min-w-0 items-center gap-1.5 self-center font-sans max-rail:col-span-full max-rail:row-start-2">
            <Face owner={pictured(who, row.source ?? { home: true })} icon={who.icon} size={20} />
            <span className="min-w-0 truncate" title={who.name}>
              {who.name}
            </span>
          </span>
        )}
        <span className="min-w-0 truncate max-rail:order-last max-rail:col-span-full max-rail:line-clamp-4 max-rail:whitespace-normal max-rail:[overflow-wrap:anywhere]">
          <bdi>{highlight(say, find)}</bdi>
        </span>
        <span className="text-muted-foreground">{times > 1 && `${num(times)} times`}</span>
      </button>
    </li>
  )
})

function RepeatLine({
  r,
  who,
  on,
  onOpen,
}: {
  r: Repeat
  who: LogOwner | null
  on: boolean
  onOpen: () => void
}) {
  return (
    <li className="border-line border-t">
      <button
        type="button"
        data-row=""
        aria-pressed={on}
        onClick={onOpen}
        className={cn(
          '-mx-2 grid min-h-[52px] w-[calc(100%+16px)] cursor-pointer grid-cols-[52px_minmax(0,1fr)_auto] items-center gap-x-3 border-0 bg-transparent px-2 py-2 text-left text-foreground hover:bg-pick',
          on && 'bg-pick',
        )}
      >
        <span className="text-right text-ui tabular-nums">{num(r.times)}</span>
        <span className="min-w-0">
          <span className={cn('block truncate', MONO)}>{r.row.say}</span>
          <span className="block truncate text-muted-foreground text-note">
            {who === null ? 'Last at ' : `${who.name}, last at `}
            {clockAt(r.last)}
          </span>
        </span>
        <span className={MONO}>
          <Level r={r.row} />
        </span>
      </button>
    </li>
  )
}

/** The lines, or the kinds of line where `runs` is null. */
export function LookLines({
  runs,
  kinds,
  source,
  find,
  open,
  onOpen,
  busy,
}: {
  runs: readonly Folded[] | null
  kinds: readonly Repeat[]
  source: LogSource
  find: string
  open: number | string | null
  onOpen: (one: number | string) => void
  busy: boolean
}) {
  const who = useWho()
  const whose = (r: Told) => ('home' in source ? who(r.source ?? source) : null)
  const days = useMemo(() => {
    const out: { day: string; runs: Folded[] }[] = []
    for (const run of runs ?? []) {
      const day = longDay(secondsOf(run.row.atNs), Date.now())
      const last = out.at(-1)
      if (last?.day === day) last.runs.push(run)
      else out.push({ day, runs: [run] })
    }
    return out
  }, [runs])
  if (runs === null)
    return (
      <ul
        aria-label="Lines that repeat"
        aria-busy={busy}
        className={cn('m-0 mt-3 list-none border-line border-b p-0', busy && 'opacity-60')}
      >
        {kinds.map((k) => (
          <RepeatLine
            key={k.like}
            r={k}
            who={whose(k.row)}
            on={open === k.like}
            onOpen={() => onOpen(k.like)}
          />
        ))}
      </ul>
    )
  return (
    <div aria-busy={busy} className={cn(busy && 'opacity-60')}>
      {days.map(({ day, runs: its }) => (
        <Fragment key={`${day} ${String(its[0]?.row.id)}`}>
          <h3 className="m-0 pt-3 pb-1.5 font-normal text-muted-foreground text-note">{day}</h3>
          <ul aria-label={`Lines of ${day}, the newest first`} className="m-0 list-none p-0">
            {its.map(({ row, times }) => (
              <LookLine
                key={row.id}
                row={row}
                times={times}
                who={whose(row)}
                find={find}
                on={open === row.id}
                onOpen={onOpen}
              />
            ))}
          </ul>
        </Fragment>
      ))}
    </div>
  )
}
