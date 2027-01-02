import type { ReactNode } from 'react'
import { canReadLogs, whyNoLogs } from '../../lib/log-counts'
import type { Stream } from '../../lib/log-source'
import { LookLog, type Tally } from '../../look/log/view'
import { HAS_SESSION, InBrowser } from '../in-browser'
import type { Look, Reading } from './reader'

export type { Look }

const NOTICE = 'm-0 text-muted-foreground text-ui'
export type LogViewProps = Reading & {
  /** To one of the logs in it; absent where the page is about this one. */
  onSource?: (source: Stream) => void
  /** Before the search field. */
  pick?: ReactNode
  /** After the ranges. */
  tools?: ReactNode
  /** The count of lines and errors, for the head of the page. */
  onSay?: (said: string) => void
  /** The same as figures. */
  onTally?: (tally: Tally) => void
}

/** The log of the whole home or of one thing: how much over the time, and the lines themselves. */
export function LogView(props: LogViewProps) {
  if (!HAS_SESSION)
    return (
      <InBrowser path={window.location.pathname + window.location.search}>
        Logs open in the browser.
      </InBrowser>
    )
  if (!canReadLogs()) return <p className={NOTICE}>{whyNoLogs()}</p>
  return <LookLog {...props} />
}
