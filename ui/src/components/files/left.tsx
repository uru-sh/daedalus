import { useEffect, useState } from 'react'
import type { AppLibrary } from '../../host/controller/generated'
import { post } from '../../lib/browser-sign-in'
import { bytes } from '../../lib/format'
import { proven, useProof } from '../access/proof'
import { TypedConfirm } from '../armed-confirm'
import { Setting } from '../device/kit'
import { HAS_SESSION, InBrowser } from '../in-browser'
import { ERROR_NOTE } from '../settings/shared'
import { AskDialog, DialogCancel, DialogFoot } from '../settings/side-panel'
import { Button } from '../ui/button'
import { useAction } from '../use-action'
import { asSentence, placeOf } from './words'

// What people brought to apps that are gone. It stays until somebody deletes it here, and nothing
// else ever does. The door asks for the name and for who it is (agent/src/service/web/access/left.rs),
// and is told an app and its folder: which one that is on the disk, the computer itself knows.

/** The computer that keeps the home, to that door. */
export const FIRST = 'first'

export function LeftBehind({
  libraries,
  computer,
  on,
  path,
  onAsked,
}: {
  libraries: readonly AppLibrary[]
  /** Its ID, or `FIRST`. */
  computer: string
  /** Its name, where it is not this one. */
  on?: string
  /** This page in the browser: an app cannot ask who it is. */
  path: string
  onAsked: () => unknown
}) {
  const all = libraries.filter((l) => l.left)
  return (
    <div data-left-behind>
      {all.map((l) => (
        <Left
          key={`${l.app}/${l.folder}`}
          l={l}
          name={all.some((o) => o !== l && o.app === l.app) ? `${l.name}, ${l.folder}` : l.name}
          computer={computer}
          {...(on === undefined ? {} : { on })}
          onAsked={onAsked}
        />
      ))}
      {!HAS_SESSION && all.some(mayGo) && (
        <div className="border-border border-t pt-3.5">
          <InBrowser path={path}>
            It is deleted in the browser, where you say who you are.
          </InBrowser>
        </div>
      )}
    </div>
  )
}

const mayGo = (l: AppLibrary) => !l.yours && !l.away && !l.going

function Left({
  l,
  name,
  computer,
  on,
  onAsked,
}: {
  l: AppLibrary
  name: string
  computer: string
  on?: string
  onAsked: () => unknown
}) {
  const [asking, setAsking] = useState(false)
  /** Taken, and not in what the computer says yet. */
  const [sent, setSent] = useState(false)
  // biome-ignore lint/correctness/useExhaustiveDependencies: what it says now is newer than the press.
  useEffect(() => setSent(false), [l.going, l.stays])
  const where = placeOf(l, on)
  const is = asSentence(l.size === null ? where : `${bytes(l.size)}, ${where}`)
  const goes = l.going || sent
  const more = goes
    ? 'It is being deleted.'
    : l.yours
      ? 'Somebody chose this folder at the computer, so Daedalus does not delete it.'
      : l.away
        ? 'Its disk is not connected. Connect it to delete this.'
        : null
  return (
    <Setting
      name={name}
      what={
        <>
          <span className="wrap-anywhere">{is}</span>
          {more !== null && <span className="block text-foreground">{more}</span>}
          {!goes && l.stays !== null && (
            <span className="block text-danger-ink wrap-anywhere">{l.stays}</span>
          )}
        </>
      }
    >
      {HAS_SESSION && !goes && mayGo(l) && (
        <Button
          size="sm"
          variant="outline"
          aria-label={`Delete what you brought to ${name}`}
          onClick={() => setAsking(true)}
        >
          Delete…
        </Button>
      )}
      {asking && (
        <Ask
          l={l}
          where={where}
          computer={computer}
          onClose={() => setAsking(false)}
          onSent={() => {
            setSent(true)
            setAsking(false)
            return onAsked()
          }}
        />
      )}
    </Setting>
  )
}

function Ask({
  l,
  where,
  computer,
  onClose,
  onSent,
}: {
  l: AppLibrary
  where: string
  computer: string
  onClose: () => void
  onSent: () => unknown
}) {
  const [typed, setTyped] = useState('')
  const proof = useProof({ className: 'w-full' })
  const { run, busy, error } = useAction()
  const ready = typed.trim() === l.name && proof.ready && !busy
  return (
    <AskDialog
      title={`Delete what you brought to ${l.name}?`}
      detail={`${l.size === null ? 'All of it' : `All ${bytes(l.size)} of it`}, ${where}, goes for good. Daedalus has no copy of it, and nothing brings it back.`}
      onClose={onClose}
    >
      <form
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault()
          if (!ready) return
          run(
            () =>
              proven(proof, (password) =>
                post('left/delete', {
                  computer,
                  app: l.app,
                  folder: l.folder,
                  name: typed.trim(),
                  password,
                }),
              ),
            { onDone: onSent },
          )
        }}
      >
        <TypedConfirm
          name={l.name}
          value={typed}
          onChange={setTyped}
          disabled={busy}
          className="flex-col items-stretch gap-1.5 text-ui"
          inputClassName="w-full"
        />
        {proof.field}
        {error !== null && (
          <p role="alert" className={ERROR_NOTE}>
            {error}
          </p>
        )}
        <DialogFoot>
          <DialogCancel />
          <Button type="submit" variant="destructive" disabled={!ready}>
            {busy ? 'Asking it' : 'Delete for good'}
          </Button>
        </DialogFoot>
      </form>
    </AskDialog>
  )
}
