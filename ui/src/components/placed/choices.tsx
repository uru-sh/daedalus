import { Link } from '@tanstack/react-router'
import { type ReactNode, useState } from 'react'
import type { AppLibrary, AppPlaces, PlacedApp } from '../../host/controller/generated'
import { forgetAppPlaceFn, putAppFn, takeAppOffFn } from '../../server/placing'
import { WhereFilesGo } from '../files/pick'
import { disksSent, type Picked, pickedOf, staysWhere } from '../files/words'
import { type Asked, AskFirst } from '../settings/ask-first'
import { deviceTo } from '../shell/open'
import { Button } from '../ui/button'
import { useAction } from '../use-action'
import { answersOf, asksWith, isMissing, othersWait, type Said } from './asks'
import { Entered } from './entered'
import { Questions } from './questions'

/** What a person can do with an app on another computer. What happens to its data is said first. */
export function Choices({
  p,
  at,
  libraries,
  link = false,
  onChanged,
}: {
  p: PlacedApp
  /** What is known of the app and its computers, where the page has it: what the app asks and needs
   * is shown before it is run again. */
  at?: AppPlaces
  /** What people brought to it there, where the page does not have `at`. */
  libraries?: readonly AppLibrary[]
  /** A way to the page of its computer, where the app is opened. */
  link?: boolean
  onChanged: () => unknown
}) {
  const [said, setSaid] = useState<Said>({})
  const { run, busy, error, what } = useAction()
  const [asked, setAsked] = useState<Asked | null>(null)
  const [typed, setTyped] = useState<Record<string, string>>({})
  const { app, name, computerName: on } = p
  const again = !p.gone && (p.is === 'stuck' || p.is === 'off')
  const its = at?.computers.find((c) => c.id === p.computer)
  const asks = asksWith(p.is, its?.questions ?? [])
  const brought = its?.libraries ?? libraries ?? []
  const [disk, setDisk] = useState<Picked | undefined>(undefined)
  const where = {
    brings: again ? (at?.brings ?? []) : [],
    disks: its?.disks ?? null,
    libraries: brought,
    on,
    picked: disk === undefined ? pickedOf(its?.disks ?? null, p.disks) : disk,
  }
  const answers = answersOf(asks, said)
  const missing = again && isMissing(at?.asks ?? [], answers, typed, p.entered)
  // With the answers as they are now. A page that has none of them knows of those said last.
  const away =
    at && its ? othersWait(its.othersStay, at.memory, its.questions, said) : again && p.othersWait
  const starts = p.is === 'off' ? 'run it again' : p.is === 'stuck' ? 'try again' : 'update it'
  const leaves =
    p.is === 'runs' && p.othersWait
      ? ` Your other apps on ${on} are away for a minute or more.`
      : ''
  const put = () =>
    run(
      () =>
        putAppFn({
          data: {
            app,
            computer: p.computer,
            values: again ? typed : {},
            answers,
            ...disksSent(where.brings, where.disks, where.libraries, where.picked),
          },
        }),
      {
        onDone: () => {
          setSaid({})
          setTyped({})
          return onChanged()
        },
        what: 'put',
      },
    )
  const off = (gone: boolean) =>
    run(() => takeAppOffFn({ data: { app, delete: gone } }), {
      onDone: onChanged,
      what: gone ? 'delete' : 'off',
    })
  const button = (id: string, label: string, doing: string, go: () => void): ReactNode => (
    <Button size="sm" variant="outline" disabled={busy || (id === 'put' && missing)} onClick={go}>
      {busy && what === id ? doing : label}
    </Button>
  )
  const stays = staysWhere(name, brought, on)
  const deleting = () =>
    setAsked({
      title: `Delete ${name} and its data?`,
      detail: `${stays === null ? 'Everything' : `${stays} Everything else`} ${name} keeps on ${on} goes with it. There is no copy, and it cannot be brought back.${leaves}`,
      yes: 'Delete it',
      go: () => off(true),
    })
  return (
    <>
      {again && (
        <>
          <WhereFilesGo {...where} onPick={setDisk} disabled={busy} />
          <Questions all={asks} said={said} onSay={setSaid} disabled={busy} />
          {at !== undefined && <Entered at={at} typed={typed} onType={setTyped} kept={p.entered} />}
        </>
      )}
      <div className="flex flex-wrap items-center gap-2">
        {p.gone ? (
          button('forget', 'Choose another computer', 'Letting go', () =>
            setAsked({
              title: `Give up what ${name} kept on ${on}?`,
              detail: `${name} starts empty on the computer you choose. What it kept stays on ${on}, and Daedalus cannot reach it there.`,
              yes: 'Give it up',
              go: () =>
                run(() => forgetAppPlaceFn({ data: { app } }), {
                  onDone: onChanged,
                  what: 'forget',
                }),
            }),
          )
        ) : p.is === 'stuck' ? (
          <>
            {button('put', 'Try again', 'Asking it', put)}
            {p.data && button('delete', 'Delete its data', 'Asking it', deleting)}
          </>
        ) : p.is === 'off' ? (
          <>
            {button('put', 'Run it again', 'Asking it', put)}
            {button('delete', 'Delete its data', 'Asking it', deleting)}
          </>
        ) : p.is === 'leaving' ? null : (
          <>
            {link && p.is === 'runs' && (
              <Button asChild size="sm" variant="outline">
                <Link {...deviceTo(p.computer, 'work')}>Where to open it</Link>
              </Button>
            )}
            {at?.newer && button('put', 'Update', 'Asking it', put)}
            {button('off', p.sent || p.data ? 'Take it off' : 'Leave it', 'Asking it', () =>
              p.sent || p.data
                ? setAsked({
                    title: `Take ${name} off ${on}?`,
                    detail: `It stops there. Its data stays on ${on}, and ${name} has it again when you run it there again.${leaves}`,
                    yes: 'Take it off',
                    go: () => off(false),
                  })
                : off(false),
            )}
            {p.data && button('delete', 'Delete it and its data', 'Asking it', deleting)}
          </>
        )}
      </div>
      {away && !p.gone && (again || (p.is === 'runs' && at?.newer)) && (
        <p className="mt-2 mb-0 text-ui">
          {`Your other apps on ${on} are away for a minute or more when you ${starts}.`}
        </p>
      )}
      {error !== null && (
        <p role="alert" className="mt-2 mb-0 text-danger-ink text-ui">
          {error}
        </p>
      )}
      <AskFirst asked={asked} onClose={() => setAsked(null)} />
    </>
  )
}
