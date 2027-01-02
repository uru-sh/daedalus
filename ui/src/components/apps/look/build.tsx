import { type BuildView, sha7 } from '../../../lib/build-display'
import type { BuildPageApp } from '../../../lib/operation-types'
import { appRepo } from '../../../lib/site'
import { useSite } from '../../../lib/site-context'
import { LookDetail as Detail, SIDE, SIDES } from '../../../look/app-facts'
import { Ago } from '../../ago'
import { BuildFacts, BuildLog, ImageRows, tookOf } from '../../build/boards'
import { CommitFiles, CommitWords } from '../../build/commit'
import { Actions, buildAt, Problems, saysOf } from '../../build/detail'
import { Found, ImageBoard } from '../../build/detection'
import { Steps } from '../../build/steps'
import { useLiveBuild } from '../../build/use-live-build'
import { ThingHead } from '../../place-head'
import { askedBy } from '../build-words'
import { useCommit } from '../commit-title'

/** One build: why it did not work, its steps and its log at the left, what is known of it at the right. */
export function LookBuild({
  name,
  app,
  initial,
}: {
  name: string
  app: BuildPageApp | null
  initial: BuildView
}) {
  const site = useSite()
  const { build, open, now } = useLiveBuild(name, initial)
  const commit = useCommit(name, build.sha)
  const url = `https://github.com/${appRepo(site, name)}/commit/${build.sha}`
  return (
    <>
      <ThingHead
        at={buildAt(name)}
        title={commit?.message.split('\n')[0] ?? `Commit ${sha7(build.sha)}`}
        aside={<Actions name={name} app={app} build={build} />}
      >
        <span>
          <span className={build.state === 'failed' ? 'text-bad' : 'text-foreground'}>
            {saysOf(build)}
          </span>
          . {askedBy(build)}, <Ago at={build.createdAt} />
        </span>
      </ThingHead>
      <div className={SIDES}>
        <div className={SIDE}>
          {commit != null && <CommitWords commit={commit} />}
          <Problems name={name} build={build} open={open} />
          <Detail title="Steps" place="build#steps">
            <Steps build={build} open={open} />
          </Detail>
          {commit != null && <CommitFiles commit={commit} compare={url} />}
          <BuildLog build={build} open={open} />
        </div>
        <div className={SIDE}>
          <Detail title="Facts" place="build#facts">
            <BuildFacts
              name={name}
              build={build}
              commit={commit}
              commitUrl={url}
              took={tookOf(build, open, now)}
            />
          </Detail>
          {build.digest !== null && (
            <Detail title="What it made" place="build#what-it-made">
              <ImageRows name={name} build={build} />
              <ImageBoard build={build} />
            </Detail>
          )}
          <Detail title="What the builder found" place="build#what-the-builder-found">
            <Found build={build} />
          </Detail>
        </div>
      </div>
    </>
  )
}
