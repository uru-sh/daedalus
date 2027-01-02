import { type ReactNode, useEffect, useState } from 'react'
import { Confirm, UNTIL_ANSWERED } from '../../look/computers/confirm'
import { Button } from '../ui/button'
import { useArmed, useOpener } from '../use-armed'
import { Setting } from './kit'

/** A setting whose button says what it costs before it does it. */
export function Costly({
  name,
  title,
  what,
  wrong,
  label,
  doing,
  cost,
  busy,
  danger = false,
  onConfirm,
}: {
  name: string
  /** Its question, where the button's word does not say what it is about. */
  title?: string
  what?: ReactNode
  /** Why it was not done, said in its place. */
  wrong?: string | null
  label: string
  /** The button's word while it is being done: "Ending it". */
  doing: string
  cost: string
  busy: boolean
  danger?: boolean
  onConfirm: () => void
}) {
  const [armed, arm, disarm] = useArmed(UNTIL_ANSWERED)
  // `busy` may be of another setting beside this one.
  const [asked, setAsked] = useState(false)
  useEffect(() => {
    if (!busy) setAsked(false)
  }, [busy])
  const working = asked && busy
  const button = useOpener(armed || working)
  return (
    <Setting
      name={name}
      what={what}
      wrong={wrong ?? undefined}
      below={
        armed && (
          <Confirm
            title={`${title ?? label}?`}
            cost={cost}
            confirm={label}
            disabled={busy}
            onCancel={disarm}
            onConfirm={() => {
              disarm()
              setAsked(true)
              onConfirm()
            }}
            className="mt-3 flex flex-col items-start gap-3 rounded-xl bg-raised p-4"
          />
        )
      }
    >
      <Button
        ref={button}
        size="sm"
        variant="outline"
        disabled={busy}
        aria-expanded={armed}
        onClick={armed ? disarm : arm}
        className={danger ? 'text-danger-ink' : undefined}
      >
        {working ? doing : `${label}…`}
      </Button>
    </Setting>
  )
}
