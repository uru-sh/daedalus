import { type BuildView, isOpenBuild, reportFailureText } from '../../lib/build-display'
import { isActiveBuildState } from '../../lib/builds'
import { cn } from '../../lib/cn'
import type { BuildPageApp } from '../../lib/operation-types'
import { buildSays } from '../apps/build-words'
import { BuildNowButton } from '../apps/builds'
import { OutIcon } from '../out-icon'
import type { At } from '../shell/open'
import { Alert, AlertDescription, AlertTitle } from '../ui/alert'
import { Button } from '../ui/button'
import { CancelBuildButton, RetryReportButton } from './actions'

/** A build stands under its app's What changed. */
export const buildAt = (name: string): At => ({
  kind: 'app',
  name,
  tab: 'deployments',
  icon: true,
  postgres: false,
  vpn: false,
  build: 'Build',
})

export function saysOf({ deploy, state }: BuildView): string {
  return state === 'failed'
    ? 'Failed, nothing changed for visitors'
    : deploy.kind === 'deployed' && deploy.result === 'ok'
      ? 'Built and put live'
      : deploy.kind === 'waiting'
        ? 'Built, going live'
        : isOpenBuild(state) || state !== 'succeeded'
          ? buildSays(state)
          : 'Built, not put live'
}

export function Actions({
  name,
  app,
  build,
}: {
  name: string
  app: BuildPageApp | null
  build: BuildView
}) {
  const refusal =
    app === null
      ? 'No app by that name.'
      : !app.buildOnBox
        ? 'Building here is off for this app.'
        : undefined
  return (
    <>
      {/* Only while something runs: a build in line has nothing to stop yet. */}
      {isActiveBuildState(build.state) && <CancelBuildButton app={name} id={build.id} />}
      <BuildNowButton
        app={name}
        label="Build it again"
        disabled={refusal !== undefined}
        reason={refusal ?? 'Builds the newest code, even if it was built before.'}
      />
      {app !== null && build.deploy.kind === 'deployed' && app.stage !== 'off' && (
        <Button asChild variant="outline">
          <a href={`https://${app.effectiveHostname}`} target="_blank" rel="noreferrer">
            Open the app <OutIcon />
          </a>
        </Button>
      )}
    </>
  )
}

const ERROR = cn(
  'm-0 overflow-auto whitespace-pre-wrap font-mono text-danger-ink [overflow-wrap:anywhere]',
  'max-h-80 border-line border-y py-3 text-note',
)

/** Why it did not work, and whether GitHub has heard. */
export function Problems({ name, build, open }: { name: string; build: BuildView; open: boolean }) {
  if (build.error === null && build.reportFailure === null) return null
  return (
    <div className="flex flex-col gap-3">
      {build.error !== null && <pre className={ERROR}>{build.error}</pre>}
      {build.reportFailure !== null && (
        <Alert variant="warning">
          <AlertTitle>
            {open ? 'GitHub has not heard about this build' : 'GitHub has not heard how it ended'}
          </AlertTitle>
          <AlertDescription>
            <p className="m-0">{reportFailureText(build.reportFailure)}</p>
            <RetryReportButton app={name} id={build.id} />
          </AlertDescription>
        </Alert>
      )}
    </div>
  )
}
