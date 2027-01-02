import { useEffect, useState } from 'react'

/** Whether a promised answer did not come: what waits for it then says so. */
export function useRefused(promise: Promise<unknown> | null): boolean {
  const [refused, setRefused] = useState<Promise<unknown> | null>(null)
  useEffect(() => {
    let live = true
    promise?.catch(() => {
      if (live) setRefused(promise)
    })
    return () => {
      live = false
    }
  }, [promise])
  return promise !== null && refused === promise
}
