import type { ReactNode } from 'react'
import { appRepo } from '../../../lib/site'
import { useSite } from '../../../lib/site-context'
import { ThingTitle } from '../../../look/thing-title'
import { useVerdict } from '../../home/reads'
import { WayUp } from '../../place-head'
import type { At } from '../../shell/open'
import { Button } from '../../ui/button'
import { WHO } from '../app-hero'
import type { LoaderData } from '../shared'

/** Longer than this it would push its neighbour out: the name is the title already. */
const SHORT = 18

/** The first page of an app you made: its head, and what is under it. */
export function LookAppHero({
  at,
  frame,
  children,
}: {
  at: At
  frame: NonNullable<LoaderData>
  children: ReactNode
}) {
  const { app, status } = frame
  const site = useSite()
  const said = useVerdict().value?.services.find(
    (s) => s.owner.kind === 'app' && s.owner.id === app.name,
  )
  const opens = !app.awaitingImage && app.stage !== 'off'
  const wrong = app.awaitingImage ? (
    <span className="text-muted-foreground">Not running yet</span>
  ) : said !== undefined && said.status !== 'fine' ? (
    <span className="text-bad">{said.says}</span>
  ) : status?.state === 'stopped' || status?.state === 'attention' ? (
    <span className="text-bad">{status.state === 'stopped' ? 'Stopped' : 'Not answering'}</span>
  ) : app.stage === 'off' ? (
    <span className="text-muted-foreground">{WHO.off}</span>
  ) : null
  return (
    <>
      <WayUp at={at} />
      <ThingTitle
        face={{ app: app.name, whose: 'own' }}
        name={app.name}
        line={app.description}
        wrong={wrong}
        aside={
          <>
            {app.sourceMode === 'local' ? (
              <code className="text-muted-foreground text-note">stacks/{app.name}/app</code>
            ) : (
              <Button asChild variant="outline">
                <a
                  href={`https://github.com/${appRepo(site, app.name)}`}
                  target="_blank"
                  rel="noreferrer"
                  title={appRepo(site, app.name)}
                >
                  See its code
                </a>
              </Button>
            )}
            {opens && (
              <Button asChild>
                <a
                  href={`https://${app.effectiveHostname}`}
                  target="_blank"
                  rel="noreferrer"
                  title={app.effectiveHostname}
                >
                  {app.name.length > SHORT ? 'Open it' : `Open ${app.name}`}
                </a>
              </Button>
            )}
          </>
        }
      />
      {children}
    </>
  )
}
