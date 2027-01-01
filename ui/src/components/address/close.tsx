import { useState } from 'react'
import { cn } from '../../lib/cn'
import { closeFn } from '../../server/address'
import { clockAt } from '../log/times'
import { ERROR_NOTE } from '../settings/shared'
import { Button } from '../ui/button'
import { useAction } from '../use-action'

/** Closing asks nothing first: it is for who is in a hurry, and nothing is lost by it. */
export function useClose(app: string, load: () => Promise<void>) {
  const { run, busy, error } = useAction()
  const [says, setSays] = useState<string | null>(null)
  const go = () =>
    run(() => closeFn({ data: { app } }), {
      invalidate: false,
      onDone: (did) => {
        setSays(did.says)
        return load()
      },
    })
  return { go, busy, error, says }
}
export type Close = ReturnType<typeof useClose>

export const CloseIt = ({
  close,
  label = 'Close it now',
  size = 'sm',
}: {
  close: Close
  label?: string
  size?: 'sm' | 'default'
}) => (
  <Button size={size} variant="outline" disabled={close.busy} onClick={close.go}>
    {close.busy ? 'Closing it' : label}
  </Button>
)

/** What a person should know of how it closed, or why it did not. */
export const CloseSaid = ({ close }: { close: Close }) => (
  <>
    {close.says !== null && (
      <p role="status" className="m-0 mt-2 text-ui">
        {close.says}
      </p>
    )}
    {close.error !== null && (
      <p role="alert" className={cn(ERROR_NOTE, 'mt-2')}>
        {close.error}
      </p>
    )}
  </>
)

export const LastVisit = ({ at }: { at: number | null }) => (
  <>{at === null ? 'no visit yet' : `last visit ${clockAt(at)}`}</>
)
