import { useRef, useState } from 'react'
import { usePoll } from '../../../components/poll'
import { client } from '../../../lib/client'
import { errorText } from '../../../lib/redact'
import { requestRebootFn } from '../../../server/host'

const HEALTH_MS = 3_000

export type RestartPhase = 'idle' | 'dispatching' | 'refused' | 'unconfirmed' | 'down' | 'back'

/**
 * The restart of the home computer, and how far it is.
 *
 * A lost reply leaves the restart unresolved, so the page watches for the service to disappear and
 * return. Reachability alone cannot prove that the kernel restarted.
 */
export function useRestart() {
  const [phase, setPhase] = useState<RestartPhase>('idle')
  const [refusal, setRefusal] = useState('')
  // "Back" only means something after a "gone": the first health poll is
  // answered by a container that has not been told to stop yet, and without
  // this the restart would report itself finished before it had begun.
  // The ref is what the poll decides on — the effect closes over it once — and
  // the state beside it is what the copy reads.
  const gone = useRef(false)
  const [sawDown, setSawDown] = useState(false)

  // Nothing will report the restart finished, so this phase asks the box
  // instead. /api/healthz is the one unauthenticated path (it is the
  // forward-auth bypass gatus uses), which is what makes it answerable the
  // moment the app is serving again.
  usePoll(
    async () => {
      if (!(await client.reachable())) {
        gone.current = true
        setSawDown(true)
        return
      }
      if (gone.current) setPhase('back')
    },
    HEALTH_MS,
    phase === 'down' || phase === 'unconfirmed',
    { own: true },
  )

  const go = () => {
    setRefusal('')
    gone.current = false
    setSawDown(false)
    setPhase('dispatching')
    void requestRebootFn()
      .then((r) => {
        if (r.state === 'unconfirmed') {
          setPhase('unconfirmed')
        } else if (r.state === 'rebooting') {
          setPhase('down')
        } else {
          setRefusal(r.reason)
          setPhase('refused')
        }
      })
      .catch((e: unknown) => {
        if (e instanceof TypeError) {
          setPhase('unconfirmed')
          return
        }
        setRefusal(errorText(e))
        setPhase('refused')
      })
  }
  const away = phase === 'dispatching' || phase === 'down' || phase === 'unconfirmed'
  const says =
    phase === 'dispatching'
      ? 'Asking your home to restart'
      : sawDown
        ? 'Connection lost. Waiting for your home to answer again…'
        : phase === 'unconfirmed'
          ? 'The answer was lost on the way. Do not press it again. Waiting for your home to answer…'
          : 'Restarting. This page will stop responding shortly.'
  return { phase, away, says, refusal, go, reset: () => setPhase('idle') }
}

export const RESTART_WATCH =
  'This page asks every few seconds and says when it is back. If you left it, open it again and look at “On for”.'
export const RESTART_BACK = 'Your home answers again. Reload the page to see how long it is on.'
