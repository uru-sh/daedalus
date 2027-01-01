import { useId, useState } from 'react'
import type { Question } from '../../host/controller/generated'
import { either } from '../../look/on'
import { Toggle } from '../slider'
import { Button } from '../ui/button'
import { useAction } from '../use-action'
import { againOf, answersOf, hintOf, isChanged, isShut, isYes, type Said } from './asks'

/** What an app asks before it runs: a switch for each, with what a yes costs. One that does not fit
 * is off and says why. */
export function Questions({
  all,
  said,
  onSay,
  disabled = false,
}: {
  all: readonly Question[]
  said: Said
  onSay: (next: Said) => void
  disabled?: boolean
}) {
  const id = useId()
  if (all.length === 0) return null
  return (
    <div data-questions>
      {all.map((q) => {
        const hint = hintOf(q)
        return (
          <div key={q.id} className="border-border border-b last:border-b-0">
            <div>
              <Toggle
                under
                label={q.label}
                {...(hint === undefined ? {} : { hint })}
                checked={isYes(q, said)}
                disabled={disabled || isShut(q, said)}
                {...(q.why === null ? {} : { describedBy: `${id}-${q.id}` })}
                onChange={(v) => onSay({ ...said, [q.id]: v })}
              />
            </div>
            {q.why !== null && (
              <p
                id={`${id}-${q.id}`}
                className={either(
                  'm-0 pb-2.5 text-muted-foreground text-ui',
                  'm-0 -mt-1.5 pb-2.5 text-note',
                )}
              >
                {q.why}
              </p>
            )}
          </div>
        )
      })}
    </div>
  )
}

/** The same for an app that runs or is on its way: another answer is sent with its button. */
export function AnswerAnew({
  all,
  again,
  newer = false,
  away,
  on,
  send,
}: {
  all: readonly Question[]
  /** It runs now, so it stops for that. */
  again: boolean
  /** It comes in another version then: there is one, and it is sent whole. */
  newer?: boolean
  /** The other apps there are away for a minute or more when it starts with these answers. */
  away: (said: Said) => boolean
  /** The computer, where it is not this one. */
  on?: string
  send: (answers: Said) => Promise<unknown>
}) {
  const [said, setSaid] = useState<Said>({})
  const { run, busy, error } = useAction()
  if (all.length === 0) return null
  return (
    <div className={either('mt-3', 'mt-3 pb-1.5')}>
      <Questions all={all} said={said} onSay={setSaid} disabled={busy} />
      {isChanged(all, said) && (
        <div className="mt-2 flex flex-wrap items-center gap-3">
          <Button
            size="sm"
            variant="outline"
            disabled={busy}
            onClick={() =>
              run(() => send(answersOf(all, said)), {
                invalidate: false,
                onDone: () => setSaid({}),
              })
            }
          >
            {busy ? 'One moment' : 'Change it'}
          </Button>
          {again && <span className="text-note text-muted-foreground">{againOf(newer)}</span>}
        </div>
      )}
      {isChanged(all, said) && away(said) && (
        <p className="mt-2 mb-0 text-ui">
          {`Your other apps${on === undefined ? '' : ` on ${on}`} are away for a minute or more when you change it.`}
        </p>
      )}
      {error !== null && (
        <p role="alert" className="mt-2 mb-0 text-danger-ink text-ui">
          {error}
        </p>
      )}
    </div>
  )
}
