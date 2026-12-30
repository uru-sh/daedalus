import type { ReactNode } from 'react'
import {
  ARM_MS,
  ArmedConfirm,
  RESTART_NOTE,
  RESTART_STATE,
} from '../../../components/armed-confirm'
import { Button } from '../../../components/ui/button'
import { useArmed, useOpener } from '../../../components/use-armed'
import { cn } from '../../../lib/cn'
import { duration, num } from '../../../lib/format'
import { either } from '../../../look/on'
import { AskRestart } from '../../../look/server/restart'
import { RESTART_BACK, RESTART_WATCH, useRestart } from './use-restart'

/* The restart control, under the case photo. Quiet at rest and deliberately
   not primary: it is one ghost button with no colour of its own, because a
   control that looks important gets clicked to find out what it does. */
/** Its section already says what it costs: no line of its own above it. */
const PLAIN = 'flex flex-col items-start gap-2.5'

type Costs = { containers: number | null; uptimeSeconds: number | null }

/** Restart the server. It asks once. */
export const RestartControl = either(InPlace, AskRestart)

function InPlace({ containers, uptimeSeconds }: Costs): ReactNode {
  const { phase, away, says, refusal, go, reset } = useRestart()
  const [armed, arm, disarm] = useArmed(ARM_MS)
  const opener = useOpener(armed)

  if (armed && phase !== 'dispatching' && phase !== 'down') {
    return (
      <ArmedConfirm
        className="flex flex-col items-start gap-3"
        cost={
          <>
            Everything on the home computer stops for a couple of minutes.{' '}
            <strong className="font-medium text-warning-ink">
              Names stop working in the whole house
            </strong>
            : Pi-hole runs here, so no phone or computer finds an address until it is back.{' '}
            {containers === null ? 'Every container' : `All ${num(containers)} containers`} stop and
            start again, and {duration(uptimeSeconds)} of uptime goes back to zero.
          </>
        }
        confirm="Restart your home"
        onConfirm={() => {
          disarm()
          go()
        }}
        onCancel={disarm}
      />
    )
  }

  if (away) {
    return (
      <div className={PLAIN}>
        <p className={RESTART_STATE}>{says}</p>
        <p className={RESTART_NOTE}>{RESTART_WATCH}</p>
      </div>
    )
  }

  return (
    <div className={PLAIN}>
      {phase === 'back' && <p className={cn(RESTART_STATE, 'text-foreground')}>{RESTART_BACK}</p>}
      {phase === 'refused' && (
        <p role="alert" className={cn(RESTART_STATE, 'text-danger-ink')}>
          {refusal}
        </p>
      )}
      <Button
        ref={opener}
        type="button"
        variant="outline"
        size="sm"
        onClick={() => {
          reset()
          arm()
        }}
      >
        Restart your home
      </Button>
    </div>
  )
}
