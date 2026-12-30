import { PageHead } from '../components/page'
import { REPORT_IS, SaveReport } from '../components/save-report'
import { Button } from '../components/ui/button'
import { errorText } from '../lib/redact'
import { Unread } from './part'

/** A page that broke: what happened, that nothing else did, and the two things one can do. */
export function FailedPage({ error, again }: { error: unknown; again: () => void }) {
  return (
    <>
      <PageHead sub title="This page did not open">
        Your apps and your data are as they were.
      </PageHead>
      <div className="flex flex-wrap items-start gap-2.5">
        <Button type="button" onClick={again}>
          Try again
        </Button>
        <SaveReport error={error} />
      </div>
      <p className="m-0 mt-3 max-w-[34rem] text-pretty text-muted-foreground text-ui">
        {REPORT_IS}
      </p>
      <p
        data-broke=""
        className="m-0 mt-7 border-line border-y py-3 font-mono text-note [overflow-wrap:anywhere]"
      >
        {errorText(error)}
      </p>
    </>
  )
}

/** One part of a page that did not come. */
export const FailedPart = ({ why, again }: { why: string; again: () => void }) => (
  <div data-broke="">
    <Unread again={again} why={why} />
  </div>
)
