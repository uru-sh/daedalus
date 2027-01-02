import { useCallback, useEffect, useState } from 'react'
import type { AddressPage } from '../../host/controller/generated'
import { errorText } from '../../lib/redact'
import { fetchAddressesFn } from '../../server/address'
import { usePoll } from '../poll'
import { soon } from './words'

export type Has = {
  page: AddressPage | null
  /** Why there is none. */
  failed: string | null
  load: () => Promise<void>
}

const SOON_MS = 1_500
const QUIET_MS = 15_000

/** What was read last: the next page that asks begins with it. */
let last: AddressPage | null = null

/** The addresses of this home on the internet. Asked once for a page and handed down. */
export function useAddresses(asks = true): Has {
  const [page, setPage] = useState(asks ? last : null)
  const [failed, setFailed] = useState<string | null>(null)
  const load = useCallback(
    () =>
      fetchAddressesFn().then(
        (said) => {
          last = said
          setPage(said)
          setFailed(null)
        },
        (e: unknown) => setFailed(errorText(e)),
      ),
    [],
  )
  useEffect(() => {
    if (asks) void load()
  }, [asks, load])
  usePoll(load, soon(page) ? SOON_MS : QUIET_MS, asks)
  return { page, failed: page === null ? failed : null, load }
}
