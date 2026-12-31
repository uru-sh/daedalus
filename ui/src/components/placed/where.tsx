import { useCallback, useEffect, useState } from 'react'
import type { AppPlaces } from '../../host/controller/generated'
import { fetchAppPlacesFn, putAppFn } from '../../server/placing'
import { OutIcon } from '../out-icon'
import { usePoll } from '../poll'
import { TextField } from '../settings/parts'
import { Button } from '../ui/button'
import { Textarea } from '../ui/textarea'
import { useAction } from '../use-action'
import { Dot } from '../viz'
import { answersOf, isNeeded, type Said } from './asks'
import { Choices } from './choices'
import { AnswerAnew, Questions } from './questions'
import { moving, nowhere, says } from './says'

const QUIET = 'm-0 text-muted-foreground text-ui'

/** Where an app is on the other computers of the home, and which of them can have it. */
export function Where({ app }: { app: string }) {
  const [at, setAt] = useState<AppPlaces | null>(null)
  const load = useCallback(
    () =>
      fetchAppPlacesFn({ data: { app } }).then(setAt, () => {
        // What was read last still stands.
      }),
    [app],
  )
  useEffect(() => {
    void load()
  }, [load])
  const placed = at?.placed ?? null
  usePoll(load, placed !== null && moving(placed) ? 2_000 : 10_000, at !== null)
  if (at === null) return null
  return (
    <section data-place="catalog#Your other computers">
      <h3 className="m-0 mb-1.5 font-semibold text-body">Your other computers</h3>
      <Body at={at} load={load} />
    </section>
  )
}

export function Body({
  at,
  load,
  page = true,
}: {
  at: AppPlaces
  load: () => Promise<void>
  /** Each computer has a page of its own here, which says where its apps open. */
  page?: boolean
}) {
  const { name, there, placed, server } = at
  const stays = 'Daedalus cannot move an app and its data yet, so it stays there.'
  if (there !== null)
    return (
      <p className={QUIET}>
        {there === 'on'
          ? `${name} runs on ${server}, with its data. ${stays}`
          : `The data of ${name} is on ${server}. ${stays}`}
      </p>
    )
  if (at.elsewhere !== null)
    return <p className={QUIET}>{`${name} runs on ${at.elsewhere} already. ${stays}`}</p>
  if (placed === null || nowhere(placed))
    return at.cannot.length > 0 ? (
      <>
        <p className={QUIET}>{`Only ${server} can run it.`}</p>
        {at.cannot.map((why) => (
          <p key={why} className={QUIET}>
            {why}
          </p>
        ))}
      </>
    ) : (
      <>
        {placed !== null && <Now at={at} placed={placed} />}
        <Choose at={at} load={load} />
      </>
    )
  const questions = at.computers.find((c) => c.id === placed.computer)?.questions ?? []
  return (
    <>
      <Now at={at} placed={placed} />
      <Choices p={placed} newer={at.newer} link={page} questions={questions} onChanged={load} />
      {!page && placed.is === 'runs' && !placed.gone && (
        <p className={`mt-3 ${QUIET}`}>
          {`Open it in Daedalus on your phone, or in the browser of ${placed.computerName}, at http://${placed.app}.localhost`}
        </p>
      )}
      {!placed.gone && (placed.is === 'runs' || placed.is === 'coming') && (
        <AnswerAnew
          all={questions}
          again={placed.is === 'runs'}
          newer={at.newer}
          send={(answers) =>
            putAppFn({
              data: { app: at.app, computer: placed.computer, values: {}, answers },
            }).then(async (did) => {
              await load()
              return did
            })
          }
        />
      )}
      {!placed.gone && placed.is === 'runs' && at.asks.length > 0 && <Again at={at} load={load} />}
      {placed.data && !placed.gone && (
        <p className={`mt-3 ${QUIET}`}>
          {`It is on ${placed.computerName} alone. Daedalus does not copy it yet.`}
        </p>
      )}
    </>
  )
}

function Now({ at, placed }: { at: AppPlaces; placed: NonNullable<AppPlaces['placed']> }) {
  const { dot, words, sub } = says(placed)
  return (
    <div className="mb-3 flex items-start gap-3">
      <span className="mt-2 flex">
        <Dot state={dot} />
      </span>
      <div className="min-w-0 flex-1">
        <p className="m-0">{words}</p>
        {sub !== null && <p className={`${QUIET} [overflow-wrap:anywhere]`}>{sub}</p>}
        {placed.is === 'runs' && placed.why !== null && (
          <p className="m-0 text-danger-ink text-ui [overflow-wrap:anywhere]">
            {`The last change was not made. ${placed.why.says}`}
          </p>
        )}
        {at.notHeld !== null && <p className={QUIET}>{at.notHeld}</p>}
        {placed.is === 'runs' && at.newer && (
          <p className={QUIET}>There is another version of it.</p>
        )}
      </div>
    </div>
  )
}

/** The computers, each with its button, or why it cannot. */
function Choose({ at, load }: { at: AppPlaces; load: () => Promise<void> }) {
  const [typed, setTyped] = useState<Record<string, string>>({})
  /** What was said for each computer: what fits is not the same on all. */
  const [said, setSaid] = useState<Record<string, Said>>({})
  const { run, busy, error, what } = useAction()
  const answers = (c: AppPlaces['computers'][number]) => answersOf(c.questions, said[c.id] ?? {})
  const missing = (c: AppPlaces['computers'][number]) =>
    at.asks.some((a) => isNeeded(a, answers(c)) && (typed[a.id] ?? '').trim() === '')
  if (at.computers.length === 0)
    return <p className={QUIET}>You have no other computer here yet.</p>
  return (
    <>
      <Entered at={at} typed={typed} onType={setTyped} />
      <ul className="m-0 list-none p-0">
        {at.computers.map((c) => (
          <li
            key={c.id}
            className="flex flex-wrap items-center gap-3 border-border border-b py-2 last:border-b-0"
          >
            <span className="min-w-0 flex-1">
              <span className="block">{c.name}</span>
              {(c.why !== null || !c.reached) && (
                <span className="block text-muted-foreground text-ui">
                  {c.why ?? 'Asleep or off. It starts there when it is back.'}
                </span>
              )}
            </span>
            {c.why === null && (
              <Button
                size="sm"
                variant="outline"
                aria-label={`Run ${at.name} on ${c.name}`}
                disabled={busy || missing(c)}
                onClick={() =>
                  run(
                    () =>
                      putAppFn({
                        data: {
                          app: at.app,
                          computer: c.id,
                          values: typed,
                          answers: answers(c),
                        },
                      }),
                    {
                      onDone: () => {
                        setTyped({})
                        return load()
                      },
                      what: c.id,
                    },
                  )
                }
              >
                {busy && what === c.id ? 'Asking it' : 'Run it there'}
              </Button>
            )}
            {c.why === null && c.questions.length > 0 && (
              <div className="w-full pl-4">
                <Questions
                  all={c.questions}
                  said={said[c.id] ?? {}}
                  onSay={(next) => setSaid({ ...said, [c.id]: next })}
                  disabled={busy}
                />
              </div>
            )}
          </li>
        ))}
      </ul>
      {error !== null && (
        <p role="alert" className="mt-2 mb-0 text-danger-ink text-ui">
          {error}
        </p>
      )}
      {at.without.map((w) => (
        <p key={w} className={`mt-2 ${QUIET}`}>
          {w}
        </p>
      ))}
      <p className={`mt-3 ${QUIET}`}>
        {at.private && 'It is private: only your own computers can have it. '}
        It keeps its data on the computer you choose and stays there. Daedalus does not copy it yet.
      </p>
    </>
  )
}

/** What a person entered for it, entered anew. */
function Again({ at, load }: { at: AppPlaces; load: () => Promise<void> }) {
  const [typed, setTyped] = useState<Record<string, string>>({})
  const { run, busy, error } = useAction()
  const on = at.placed
  if (on === null) return null
  return (
    <form
      className="mt-4"
      onSubmit={(e) => {
        e.preventDefault()
        run(() => putAppFn({ data: { app: at.app, computer: on.computer, values: typed } }), {
          onDone: () => {
            setTyped({})
            return load()
          },
        })
      }}
    >
      <Entered at={at} typed={typed} onType={setTyped} kept={on.entered} />
      <Button
        type="submit"
        size="sm"
        variant="outline"
        disabled={busy || Object.values(typed).every((v) => v.trim() === '')}
      >
        {busy ? 'Asking it' : 'Use this instead'}
      </Button>
      {error !== null && (
        <p role="alert" className="mt-2 mb-0 text-danger-ink text-ui">
          {error}
        </p>
      )}
    </form>
  )
}

/** Fields for what the app needs from a person. It goes to its computer alone. */
function Entered({
  at: { asks, computers },
  typed,
  onType,
  kept = [],
}: {
  at: AppPlaces
  typed: Record<string, string>
  onType: (next: Record<string, string>) => void
  /** Those its computer has already. */
  kept?: readonly string[]
}) {
  if (asks.length === 0) return null
  const all = computers.flatMap((c) => c.questions)
  const labels = (ids: readonly string[]) =>
    ids.map((id) => all.find((q) => q.id === id)?.label ?? id).join(', ')
  return (
    <div className="mb-4 grid gap-3">
      {asks.map((a) => {
        const label = a.variable ?? `${a.id}, a line for each: NAME=value`
        const value = typed[a.id] ?? ''
        const type = (v: string) => onType({ ...typed, [a.id]: v })
        const hint = (
          <>
            {a.text ?? (a.required ? 'It does not run without it.' : 'It also runs without it.')}
            {a.questions.length > 0 && ` Only for: ${labels(a.questions)}.`}
            {kept.includes(a.id) && ' It has one already.'}
            {a.url !== null && (
              <>
                {' '}
                <a href={a.url} target="_blank" rel="noreferrer noopener">
                  Where to get it <OutIcon />
                </a>
              </>
            )}
          </>
        )
        return a.variable === null ? (
          <div key={a.id} className="flex flex-col gap-1.5 text-left">
            <label htmlFor={`entered-${a.id}`} className="font-semibold text-ui">
              {label}
            </label>
            <Textarea
              id={`entered-${a.id}`}
              value={value}
              spellCheck={false}
              autoComplete="off"
              onChange={(e) => type(e.target.value)}
            />
            <span className="text-muted-foreground text-note">{hint}</span>
          </div>
        ) : (
          <TextField
            key={a.id}
            label={label}
            type="password"
            autoComplete="off"
            value={value}
            onValue={type}
            hint={hint}
          />
        )
      })}
    </div>
  )
}
