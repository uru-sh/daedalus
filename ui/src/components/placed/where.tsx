import { useCallback, useEffect, useState } from 'react'
import type { AppPlaces } from '../../host/controller/generated'
import { cn } from '../../lib/cn'
import { either, LOOK } from '../../look/on'
import { LeadDot } from '../../look/shapes'
import { fetchAppPlacesFn, putAppFn } from '../../server/placing'
import { AddressRow } from '../address/row'
import { type Has, useAddresses } from '../address/use-addresses'
import { ItsFiles } from '../files/its-files'
import { WhereFilesGo } from '../files/pick'
import { disksSent, type Picked, pickedOf } from '../files/words'
import { usePoll } from '../poll'
import { Button } from '../ui/button'
import { useAction } from '../use-action'
import { answersOf, isMissing, othersWait, type Said } from './asks'
import { Choices } from './choices'
import { Entered } from './entered'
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
  const has = useAddresses()
  if (at === null) return null
  return (
    <section data-place="catalog#Your other computers">
      <h3 className="m-0 mb-1.5 font-semibold text-body">Your other computers</h3>
      <Body at={at} load={load} has={has} />
    </section>
  )
}

export function Body({
  at,
  load,
  has,
  page = true,
}: {
  at: AppPlaces
  load: () => Promise<void>
  /** The addresses of this home on the internet. */
  has: Has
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
  const its = at.computers.find((c) => c.id === placed.computer)
  const questions = its?.questions ?? []
  const away = (said: Said) => othersWait(its?.othersStay, at.memory, questions, said)
  return (
    <>
      <Now at={at} placed={placed} waits={its?.libraries.some((l) => l.away) === true} />
      {!placed.gone && (its?.libraries ?? []).length > 0 && (
        <div className="-mt-2 mb-3">
          <ItsFiles libraries={its?.libraries ?? []} on={placed.computerName} />
        </div>
      )}
      <Choices p={placed} at={at} link={page} onChanged={load} />
      {!page && placed.is === 'runs' && !placed.gone && (
        <p className={`mt-3 ${QUIET}`}>
          {`Open it in Daedalus on your phone, or in the browser of ${placed.computerName}, at http://${placed.app}.localhost`}
        </p>
      )}
      <AddressRow has={has} app={at.app} name={name} className="my-3" />
      {!placed.gone && (placed.is === 'runs' || placed.is === 'coming') && (
        <AnswerAnew
          all={questions}
          again={placed.is === 'runs'}
          newer={at.newer}
          away={away}
          on={placed.computerName}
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
      {!placed.gone && placed.is === 'runs' && at.asks.length > 0 && (
        <Again at={at} away={away({})} load={load} />
      )}
      {placed.data && !placed.gone && (
        <p className={`mt-3 ${QUIET}`}>
          {`It is on ${placed.computerName} alone. Daedalus does not copy it yet.`}
        </p>
      )}
    </>
  )
}

function Now({
  at,
  placed,
  waits = false,
}: {
  at: AppPlaces
  placed: NonNullable<AppPlaces['placed']>
  /** For a disk that is away, which is said with its files. */
  waits?: boolean
}) {
  const { dot, words, sub } = says(placed)
  return (
    <div className="mb-3 flex items-start gap-3">
      <LeadDot state={dot} />
      <div className="min-w-0 flex-1">
        <p className={cn('m-0', LOOK && dot === 'bad' && 'text-bad')}>{words}</p>
        {sub !== null && !(waits && placed.is === 'coming') && (
          <p className={`${QUIET} [overflow-wrap:anywhere]`}>{sub}</p>
        )}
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
  const [picked, setPicked] = useState<Record<string, Picked>>({})
  const { run, busy, error, what } = useAction()
  const disk = (c: AppPlaces['computers'][number]) => picked[c.id] ?? pickedOf(c.disks)
  const answers = (c: AppPlaces['computers'][number]) => answersOf(c.questions, said[c.id] ?? {})
  const missing = (c: AppPlaces['computers'][number]) => isMissing(at.asks, answers(c), typed)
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
              <span className={either('block', 'block font-medium text-ui')}>{c.name}</span>
              {(c.why !== null || !c.reached) && (
                <span className="block text-muted-foreground text-ui">
                  {c.why ?? 'Asleep or off. It starts there when it is back.'}
                </span>
              )}
              {c.why === null &&
                othersWait(c.othersStay, at.memory, c.questions, said[c.id] ?? {}) && (
                  <span className="block text-ui">
                    Your other apps there are away for a minute or more while it is added.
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
                          ...disksSent(at.brings, c.disks, c.libraries, disk(c)),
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
            {c.why === null && (
              <div className={either('w-full pl-4 empty:hidden', 'w-full empty:hidden')}>
                {c.libraries.length > 0 && <ItsFiles libraries={c.libraries} on={c.name} />}
                <WhereFilesGo
                  brings={at.brings}
                  disks={c.disks}
                  libraries={c.libraries}
                  on={c.name}
                  picked={disk(c)}
                  onPick={(to) => setPicked({ ...picked, [c.id]: to })}
                  disabled={busy}
                />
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
function Again({
  at,
  away,
  load,
}: {
  at: AppPlaces
  /** The other apps there are, for a minute or more. */
  away: boolean
  load: () => Promise<void>
}) {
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
      {away && (
        <p className="mt-2 mb-0 text-ui">
          {`Your other apps on ${on.computerName} are away for a minute or more when you use this instead.`}
        </p>
      )}
      {error !== null && (
        <p role="alert" className="mt-2 mb-0 text-danger-ink text-ui">
          {error}
        </p>
      )}
    </form>
  )
}
