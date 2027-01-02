import type { Check } from '../../lib/readiness'
import { ALL } from '../../look/part'
import { Ticked } from '../../look/shapes'
import { Section } from '../viz'

const DOT = { ok: 'ok', warn: 'warn', unknown: 'off' } as const

/** What was found in the repository. */
export function CanItBeBuilt({
  checks,
  name,
  wrong,
  host,
  asking,
  onAgain,
}: {
  /** Null before the first answer. */
  checks: readonly Check[] | null
  name: string
  /** Why the name cannot be used. */
  wrong: string | null
  host: string
  asking: boolean
  onAgain: () => void
}) {
  return (
    <Section
      title="Can it be built?"
      aside={
        <button type="button" className={ALL} onClick={onAgain} disabled={asking}>
          Look again
        </button>
      }
    >
      <ul className="m-0 list-none p-0" aria-busy={asking}>
        <Line
          dot={wrong === null ? 'ok' : 'bad'}
          name={wrong === null ? 'The name is free' : `It cannot be called ${name}`}
          what={wrong ?? host}
        />
        {checks === null ? (
          <Line dot="run" name="Looking in the repository" what="A few seconds" />
        ) : (
          checks.map((c) => <Line key={c.id} dot={DOT[c.state]} name={c.label} what={c.detail} />)
        )}
      </ul>
    </Section>
  )
}

function Line({
  dot,
  name,
  what,
}: {
  dot: 'ok' | 'warn' | 'off' | 'bad' | 'run'
  name: string
  what: string
}) {
  return (
    <li className="flex items-center gap-3.5 border-border border-b py-2.5 last:border-b-0">
      <Ticked state={dot} />
      <span className="min-w-0">
        <b className="block font-semibold">{name}</b>
        <span className="block text-muted-foreground text-ui [overflow-wrap:anywhere]">{what}</span>
      </span>
    </li>
  )
}
