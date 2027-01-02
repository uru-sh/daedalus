import { RebootRequired } from '../../../components/reboot-required'
import { MONO, NOTE } from '../../../components/tokens'
import { Alert, AlertDescription, AlertTitle } from '../../../components/ui/alert'
import type { VersionUpdateStatus } from '../../../host/update-status'
import { cn } from '../../../lib/cn'
import { REBOOT_REQUIRED } from '../../../lib/reboot-required'
import { either } from '../../../look/on'

// What the version boards share: the option rows, the confirm box, and the
// run as drawn under the button. The version update is one
// (`version-update`, host/update-status.ts), so a run of another target is not this tab's to
// report. Apps › AI › T3 Code draws its run with this too.

export const OPTION = either(
  'flex w-full min-w-0 cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-left transition-colors bg-raised hover:bg-lifted',
  'flex min-h-10 w-full min-w-0 cursor-pointer items-center gap-2.5 border-line border-t py-1.5 text-left max-rail:min-h-[46px] before:mr-0.5 before:size-4 before:flex-none before:rounded-full before:shadow-[inset_0_0_0_1px_var(--input)] hover:before:shadow-[inset_0_0_0_1px_var(--ink)]',
)
export const OPTION_ON = either(
  'bg-lifted hover:bg-lifted',
  'before:shadow-[inset_0_0_0_5px_var(--ink)] hover:before:shadow-[inset_0_0_0_5px_var(--ink)]',
)
export const OPTIONS = either(
  'm-0 flex min-w-0 flex-col gap-1.5 border-0 p-0',
  'm-0 flex min-w-0 flex-col border-0 border-line border-b p-0',
)
export const CONFIRM = 'rounded-2xl bg-raised px-4.5 py-3.5'

/** Longer than this is a checksum, not a version. */
const SHORT = 24

const PHASE: Record<string, string> = {
  validating: 'Checking the request',
  waiting: 'Waiting for another rebuild to finish',
  writing: 'Writing the new version down',
  committing: 'Saving it to the configuration',
  building: 'Building',
  snapshotting: 'Copying the saved data first',
  switching: 'Switching. The server restarts now',
  verifying: 'Waiting for the server to come up on the new version',
  'rolling-back': 'Going back',
  pushing: 'Sending the change to GitHub',
}

export function VersionProgress({
  target,
  status: s,
  running,
  refusal,
}: {
  /** The fleet.versionPins id this tab moves. */
  target: string
  status: VersionUpdateStatus
  running: boolean
  refusal: string | null
}) {
  const phase = (p: string) => PHASE[p] ?? p
  if (refusal !== null)
    return (
      <p role="alert" className={cn(NOTE, 'm-0 text-danger-ink')}>
        {refusal}
      </p>
    )
  if (s.id === null || s.target !== target) return null
  // A pin is a version and its checksums; the version is what anyone reads, the rest is folded.
  const [short, long] = [true, false].map((want) =>
    s.moves.filter((m) => m.to.length <= SHORT === want),
  )
  const moved = (short ?? []).map((m) => `${m.from} → ${m.to}`).join(', ')
  if (running || s.state === 'running') {
    return (
      <p className={cn(NOTE, 'm-0')}>
        {phase(s.phase)}…{moved === '' ? '' : ` (${moved})`}
      </p>
    )
  }
  if (s.state === 'done' && s.phase === REBOOT_REQUIRED) {
    return (
      <div>
        <RebootRequired note={s.error} />
      </div>
    )
  }
  if (s.state === 'done') {
    return (
      <div className={cn(NOTE, 'm-0 text-foreground')}>
        {s.phase === 'no-change'
          ? 'Already there, nothing to move'
          : `Updated${moved === '' ? '' : `: ${moved}`}${s.commit === null || s.commit === '' ? '' : ` (commit ${s.commit})`}.`}
        {s.snapshot !== '' && (
          <>
            {' '}
            The way back is <span className={MONO}>{s.snapshot}</span>.
          </>
        )}
        {long !== undefined && long.length > 0 && (
          <details className="mt-1 text-muted-foreground">
            <summary className="w-fit cursor-pointer">Its checksums</summary>
            {long.map((m) => (
              <span key={m.field} className={cn(MONO, 'block [overflow-wrap:anywhere]')}>
                {m.field}: {m.from} → {m.to}
              </span>
            ))}
          </details>
        )}
      </div>
    )
  }
  if (s.state === 'failed') {
    return (
      <Alert variant="destructive">
        <AlertTitle>
          The update failed{s.rolledBack ? ' and was undone' : ''}. It stopped at: {phase(s.phase)}.
        </AlertTitle>
        <AlertDescription>
          <pre className="m-0 max-h-[12rem] overflow-auto text-note whitespace-pre-wrap">
            {s.error}
          </pre>
        </AlertDescription>
      </Alert>
    )
  }
  return null
}
