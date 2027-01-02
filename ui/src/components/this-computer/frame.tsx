import { useLayoutEffect } from 'react'
import { useResolvedScheme } from '../../lib/scheme'
import type { Scheme } from '../../lib/theme'

/** The page of the device an app runs on. */
export const THIS_COMPUTER = '/this-computer'

/** Day or night, for a page drawn before anyone said which is theirs. */
export function OwnTheme({ scheme }: { scheme: Scheme }) {
  const resolved = useResolvedScheme(scheme)
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = resolved
  }, [resolved])
  return null
}
