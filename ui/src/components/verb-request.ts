import { useEffect, useRef, useState } from 'react'
import type { ActionOutcome } from '../host/controller/generated'
import { followRequest } from '../lib/follow-request'
import type { ModelActionResult } from '../lib/operation-types'
import { errorText } from '../lib/redact'
import { useFocusBack } from './focus-back'

/** How it went, or that the computer is asleep and was not reached. */
export type VerbOutcome = ActionOutcome | { state: 'asleep'; detail: string }

/** The words of one that was refused or failed; null for every other, one that waits too. */
export const wentWrong = (o: VerbOutcome | null): string | null =>
  o === null || o.state === 'running' || o.state === 'done' || o.state === 'asleep'
    ? null
    : o.detail || 'It did not say why it stopped.'

/** What to say of a computer that was not reached. */
export const asleepSays = (o: VerbOutcome | null): string | null =>
  o?.state === 'asleep' ? o.detail : null

/**
 * lib/follow-request.ts as a hook: one request at a time, followed to its
 * ending in the browser, for a button that must say how its verb went. `outcome` is the last one
 * (or the running one), null before the first click; `send` answering not ok,
 * or throwing, is a refusal and never reached the machine; one for a computer
 * that is asleep is none.
 */
export function useVerbRequest(opts: {
  get: (request: string) => Promise<ActionOutcome | null>
  waitMs: number
  /** Once per ending — router.invalidate lives in the caller. */
  onSettle?: (o: VerbOutcome) => void
}): {
  busy: boolean
  outcome: VerbOutcome | null
  start: (send: () => Promise<ModelActionResult>) => void
} {
  const [busy, setBusy] = useState(false)
  const [outcome, setOutcome] = useState<VerbOutcome | null>(null)
  const keepFocus = useFocusBack(busy)
  const latest = useRef(opts)
  latest.current = opts
  const gone = useRef(false)
  useEffect(
    () => () => {
      gone.current = true
    },
    [],
  )

  return {
    busy,
    outcome,
    start: (send) => {
      keepFocus()
      setBusy(true)
      setOutcome({ state: 'running', detail: '' })
      void (async () => {
        let sent: ModelActionResult
        try {
          sent = await send()
        } catch (e) {
          sent = { ok: false, reason: errorText(e) }
        }
        const follow = (request: string) =>
          followRequest(() => latest.current.get(request), {
            waitMs: latest.current.waitMs,
            onProgress: (p) => {
              if (!gone.current) setOutcome(p)
            },
            stop: () => gone.current,
          })
        const o: VerbOutcome = sent.ok
          ? await follow(sent.value)
          : { state: 'waits' in sent ? 'asleep' : 'refused', detail: sent.reason }
        if (gone.current) return
        setOutcome(o)
        setBusy(false)
        latest.current.onSettle?.(o)
      })()
    },
  }
}
