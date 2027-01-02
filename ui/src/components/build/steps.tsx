import { ChevronDownIcon } from 'lucide-react'
import { type BuildView, buildTimeline, type TimelineStep } from '../../lib/build-display'
import { ms } from '../../lib/format'
import { FACT_ROW } from '../../look/app-facts'
import { Ticked } from '../../look/shapes'

const NAMES: Record<string, string> = {
  cloning: 'Fetch the code',
  detecting: 'Look at what it is',
  checking: 'Check it',
  building: 'Build',
  publishing: 'Publish the image',
}

/** The steps of a build. One line when all of them passed: then nobody has to read them. */
export function Steps({ build, open }: { build: BuildView; open: boolean }) {
  const steps = buildTimeline(build.state, build.timings)
  if (build.state !== 'succeeded') return <StepList build={build} steps={steps} open={open} />
  const took = steps.reduce((sum, s) => sum + (s.ms ?? 0), 0)
  return (
    <details className="group/steps">
      <summary
        className={`${FACT_ROW} cursor-pointer list-none [&::-webkit-details-marker]:hidden`}
      >
        <span className="inline-flex items-center gap-2.5">
          <Mark status="done" /> Every step passed
        </span>
        <span className="inline-flex items-center gap-2 text-muted-foreground tabular-nums">
          {ms(took)}
          <ChevronDownIcon className="size-4 group-open/steps:rotate-180" aria-hidden="true" />
        </span>
      </summary>
      <StepList build={build} steps={steps} open={false} />
    </details>
  )
}

function StepList({
  build,
  steps,
  open,
}: {
  build: BuildView
  steps: TimelineStep[]
  open: boolean
}) {
  return (
    <>
      <ol className="m-0 list-none p-0">
        {steps.map((s) => (
          <li key={s.phase} className={FACT_ROW}>
            <span className="inline-flex min-w-0 items-center gap-2.5">
              <Mark status={s.status} />
              <span className={quiet(s.status) ? 'text-muted-foreground' : undefined}>
                {NAMES[s.phase] ?? s.phase}
              </span>
              {s.phase === 'checking' && <Checks build={build} />}
            </span>
            <span className="flex-none text-muted-foreground tabular-nums">{says(s, open)}</span>
          </li>
        ))}
      </ol>
      {open && build.phase !== '' && (
        <p className="m-0 mt-2 text-muted-foreground text-note">Now: {build.phase}</p>
      )}
    </>
  )
}

const quiet = (s: TimelineStep['status']) => s === 'pending' || s === 'skipped'

function says(s: TimelineStep, open: boolean): string {
  if (s.ms !== null) return ms(s.ms)
  if (s.status === 'failed') return 'Failed'
  if (s.status === 'running') return 'Now'
  if (s.status === 'skipped') return 'Did not run'
  return open ? 'Next' : 'Not reached'
}

const Mark = ({ status }: { status: TimelineStep['status'] }) => (
  <Ticked
    state={
      status === 'done' ? 'ok' : status === 'failed' ? 'bad' : status === 'running' ? 'run' : 'off'
    }
  />
)

/** The app's own checks, by name. */
function Checks({ build }: { build: BuildView }) {
  const { checks } = build
  if (checks === null) return null
  const names = checks.ran.filter((c) => c !== checks.failed)
  if (names.length === 0 && checks.failed === null) return null
  return (
    <span className="min-w-0 truncate text-muted-foreground text-ui">
      {names.join(', ')}
      {checks.failed !== null && (
        <span className="text-danger-ink">
          {names.length > 0 ? ', ' : ''}
          {checks.failed} failed
        </span>
      )}
    </span>
  )
}
