import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { REPORT_IS, SaveReport } from '../components/save-report'
import { Button } from '../components/ui/button'
import { errorText } from '../lib/redact'
import { SEARCH } from '../lib/search-event'
import { Unread } from './part'

/** A page that is not there or did not come: one sentence large, what it means, what one can do. */
const Says = ({
  title,
  line,
  children,
  more,
}: {
  title: string
  line: string
  children: ReactNode
  more?: ReactNode
}) => (
  <div className="max-w-[520px] pt-[86px] max-rail:pt-12">
    <h1 data-page-title className="m-0 -ml-[0.05em] text-balance text-foreground text-title">
      {title}
    </h1>
    <p className="m-0 mt-[18px] text-pretty text-muted-foreground text-state">{line}</p>
    <div className="mt-6 flex flex-wrap items-start gap-2.5">{children}</div>
    {more}
  </div>
)

/** A page that broke: what happened, that nothing else did, and the two things one can do. */
export const FailedPage = ({ error, again }: { error: unknown; again: () => void }) => (
  <Says
    title="This page could not be shown"
    line={`Your apps and your data are as they were. Try again. ${REPORT_IS}`}
    more={
      <div data-broke="" className="mt-10 border-line border-t pt-4">
        <p className="m-0 text-muted-foreground text-note">What it said</p>
        <p className="m-0 mt-1.5 font-mono text-note [overflow-wrap:anywhere]">
          {errorText(error)}
        </p>
      </div>
    }
  >
    <Button type="button" onClick={again}>
      Try again
    </Button>
    <SaveReport error={error} />
  </Says>
)

/** An address that leads nowhere, whatever it was meant to name. */
export const MissingPage = () => (
  <Says
    title="There is nothing at this address"
    line="The app or computer may have been removed, or the address has a mistake in it."
  >
    <Button asChild>
      <Link to="/">Go to Home</Link>
    </Button>
    <Button variant="outline" type="button" onClick={() => window.dispatchEvent(new Event(SEARCH))}>
      Search
    </Button>
  </Says>
)

/** One part of a page that did not come. */
export const FailedPart = ({ why, again }: { why: string; again: () => void }) => (
  <div data-broke="">
    <Unread again={again} why={why} />
  </div>
)
