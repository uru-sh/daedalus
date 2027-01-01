import { called } from '../../lib/called'
import { cn } from '../../lib/cn'
import { either } from '../../look/on'
import type { UpdatesData } from '../../modules/system/data/updates'
import type { usePolledStatus } from '../status'
import { Button } from '../ui/button'
import { ranSays, Steps, Wrote } from './run'

// A run of one update or of several: what it moves, its steps, and how it ended.

const andAll = (names: readonly string[]) =>
  names.length < 2
    ? (names[0] ?? 'It')
    : `${names.slice(0, -1).join(', ')} and ${names.at(-1) ?? ''}`

export function Running({
  poll,
  names,
  fallback,
  onDone,
}: {
  poll: ReturnType<typeof usePolledStatus<UpdatesData['status']>>
  names: string[]
  fallback: string[]
  onDone: () => void
}) {
  // Until the run writes its first word, the answer is still the one before.
  const s =
    poll.running && poll.status.state !== 'running'
      ? { ...poll.status, state: 'running' as const, phase: 'validating', error: '', moves: [] }
      : poll.status
  const all = names.length > 0 ? names : fallback
  const { title, says } = ranSays(s, andAll(all), all.length > 1)
  return (
    <section aria-live="polite" className={cn('flex flex-col gap-5', either('', 'max-w-[46rem]'))}>
      <header>
        <h2 className={cn('m-0 [overflow-wrap:anywhere]', either('text-section', 'text-detail'))}>
          {title}
        </h2>
        <p className="m-0 text-body text-muted-foreground">{says}</p>
      </header>
      {(poll.running || s.state === 'failed') && <Steps status={s} />}
      {s.moves.length > 0 && (
        <ul className="m-0 list-none p-0 text-ui">
          {s.moves.map((m) => (
            <li
              key={m.container}
              className="flex min-h-11 items-center gap-4 border-border border-t py-2"
            >
              <b className="min-w-0 flex-1 truncate font-semibold">
                {either(m.container, called(m.container))}
              </b>
              <span className="text-muted-foreground tabular-nums">
                {m.changed
                  ? m.fromTag === m.toTag
                    ? `${m.toTag}, a new build`
                    : `${m.fromTag} to ${m.toTag}`
                  : `${m.toTag}, as it was`}
              </span>
            </li>
          ))}
        </ul>
      )}
      {!poll.running && <Wrote status={s} />}
      {!poll.running && (
        <Button type="button" className="self-start" onClick={onDone}>
          Done
        </Button>
      )}
    </section>
  )
}
