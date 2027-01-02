import { createFileRoute, notFound } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { Ago, Until, When } from '../components/ago'
import { VercelDeploys } from '../components/apps/offbox-deploys'
import { PLATFORM_ICONS } from '../components/apps/platform-icons'
import { GuardedAwait } from '../components/error'
import { OutIcon } from '../components/out-icon'
import { WayUp } from '../components/place-head'
import { Button } from '../components/ui/button'
import type { DotState } from '../components/viz'
import type { ExternalApp, PagesDetail, SiteState, VercelDetail } from '../lib/external-apps'
import { compact, DASH } from '../lib/format'
import { known } from '../lib/known'
import { FACT_ROW, Fact, LookDetail, SIDE, SIDES } from '../look/app-facts'
import { MissingPage } from '../look/failed'
import { ThingTitle } from '../look/thing-title'
import { fetchOffboxDetail, fetchOffboxSite } from '../server/registry'

// One site kept elsewhere, as its platform reports it. What it is comes from the list, so the head
// draws at once; the rest is asked afresh. Nothing here writes.

export const Route = createFileRoute('/apps/offbox/$id')({
  loader: async ({ params }) => {
    const site = await known(`offbox/${params.id}`, () =>
      fetchOffboxSite({ data: { id: params.id } }),
    )
    if (site === null) throw notFound()
    return { site, detail: fetchOffboxDetail({ data: { id: params.id } }) }
  },
  component: () => <LookSite />,
  notFoundComponent: MissingPage,
})

const HOW: Record<SiteState, readonly [DotState, string]> = {
  live: ['ok', 'Live'],
  building: ['run', 'Building'],
  failed: ['bad', 'The last publish failed'],
  unknown: ['off', 'Not known'],
}

/** What it is and who keeps it. */
function About({ site }: { site: ExternalApp }) {
  return (
    <LookDetail title="Site">
      {site.warnings.map((w) => (
        <div key={w} className={FACT_ROW}>
          <span className="inline-flex items-center gap-2 text-bad">{w}</span>
        </div>
      ))}
      <Fact k="Address">
        <a href={`https://${site.host}`} target="_blank" rel="noreferrer">
          {site.host}
        </a>
      </Fact>
      <Fact k="Kept by">
        <a
          href={site.dashboardUrl}
          target="_blank"
          rel="noreferrer"
          className="inline-flex items-center gap-1.5 align-middle"
        >
          {PLATFORM_ICONS[site.platform]} {site.platform} <OutIcon />
        </a>
      </Fact>
      <Fact k="Code">
        {site.repo === null ? (
          DASH
        ) : (
          <a href={`https://github.com/${site.repo}`} target="_blank" rel="noreferrer">
            {site.repo} <OutIcon />
          </a>
        )}
      </Fact>
      <Fact k="Last published">
        {site.deployed === null ? DASH : <When at={site.deployed.at} />}
      </Fact>
      {/* The new head has it, large. */}
    </LookDetail>
  )
}

/** The same: its head with its picture, what it did at the left, what it is at the right. */
function LookSite() {
  const { site, detail } = Route.useLoaderData()
  return (
    <>
      <WayUp at={{ kind: 'page', key: 'apps:apps', sub: site.name }} />
      <ThingTitle
        face={{ app: site.name, whose: 'own' }}
        name={site.name}
        line={site.description ?? ''}
        wrong={
          site.state === 'live' ? null : (
            <span className={site.state === 'failed' ? 'text-bad' : 'text-muted-foreground'}>
              {HOW[site.state][1]}
            </span>
          )
        }
        aside={
          <Button asChild>
            <a href={`https://${site.host}`} target="_blank" rel="noreferrer">
              {site.name.length > 18 ? 'Open it' : `Open ${site.name}`}
            </a>
          </Button>
        }
      />
      <GuardedAwait
        resetKey={site.id}
        promise={detail}
        fallback={<Sides left={null} right={<About site={site} />} />}
      >
        {(d) =>
          d === null ? (
            <Sides
              left={<p className="m-0 text-muted-foreground">{site.platform} did not answer.</p>}
              right={<About site={site} />}
            />
          ) : d.kind === 'pages' ? (
            <Sides
              left={<PagesChanges site={site} d={d.detail} />}
              right={
                <>
                  <About site={site} />
                  <PagesHow d={d.detail} />
                </>
              }
            />
          ) : (
            <Sides
              left={
                <>
                  <VercelVisitors d={d.detail} />
                  <VercelDeploys d={d.detail} />
                </>
              }
              right={
                <>
                  <About site={site} />
                  <VercelRest d={d.detail} />
                </>
              }
            />
          )
        }
      </GuardedAwait>
    </>
  )
}

const Sides = ({ left, right }: { left: ReactNode; right: ReactNode }) => (
  <div className={SIDES}>
    <div className={SIDE}>{left}</div>
    <div className={SIDE}>{right}</div>
  </div>
)

function PagesHow({ d }: { d: PagesDetail }) {
  const c = d.certificate
  return (
    <LookDetail title="How it is published">
      <Fact k="Built by">
        {d.buildType === 'workflow'
          ? 'A GitHub workflow'
          : d.buildType === 'legacy'
            ? 'GitHub, from a branch'
            : DASH}
      </Fact>
      <Fact k="From">
        {d.source === null ? DASH : <code>{`${d.source.branch} ${d.source.path}`}</code>}
      </Fact>
      <Fact k="Always over HTTPS">{d.httpsEnforced ? 'Yes' : 'No'}</Fact>
      <Fact k="Certificate">
        {c === null ? (
          DASH
        ) : (
          <>
            {c.state.charAt(0).toUpperCase() + c.state.slice(1)}
            {c.expiresAt !== null && (
              <>
                , ends {c.expiresAt.slice(0, 10)}, in <Until at={c.expiresAt} />
              </>
            )}
          </>
        )}
      </Fact>
    </LookDetail>
  )
}

function PagesChanges({ site, d }: { site: ExternalApp; d: PagesDetail }) {
  return (
    <LookDetail title="What changed">
      {d.deploys.length === 0 && (
        <p className="m-0 py-2.5 text-muted-foreground">GitHub has none.</p>
      )}
      {d.deploys.map((x) => (
        <div key={`${x.at}${x.sha ?? ''}`} className={FACT_ROW}>
          <span className="min-w-0">
            {/* Published is what is expected; anything else is the news. */}
            {x.state === 'deployed' || x.state === 'success' ? (
              'Published'
            ) : (
              <span className="text-bad">{x.state === 'failure' ? 'Failed' : x.state}</span>
            )}
            {x.sha !== null && (
              <code className="ml-3 text-muted-foreground text-ui">{x.sha.slice(0, 7)}</code>
            )}
          </span>
          <span className="flex-none text-muted-foreground tabular-nums">
            <Ago at={x.at} />
          </span>
        </div>
      ))}
      {site.repo !== null && (
        <a
          href={`https://github.com/${site.repo}/deployments/github-pages`}
          target="_blank"
          rel="noreferrer"
          className="mt-2 inline-block text-muted-foreground text-ui"
        >
          All on GitHub <OutIcon />
        </a>
      )}
    </LookDetail>
  )
}

function VercelVisitors({ d }: { d: VercelDetail }) {
  return (
    <LookDetail title="Visitors">
      {d.analytics === null ? (
        <p className="m-0 py-2.5 text-muted-foreground">
          Counting is off for this site at Vercel (Web Analytics).
        </p>
      ) : (
        d.analytics.map((a) => (
          <Fact key={a.days} k={`Last ${String(a.days)} days`}>
            {compact(a.visitors)} visitors, {compact(a.pageviews)} pages
          </Fact>
        ))
      )}
    </LookDetail>
  )
}

function VercelRest({ d }: { d: VercelDetail }) {
  const f = d.firewall
  return (
    <>
      <LookDetail title="Firewall, last 24 hours">
        {f === null ? (
          <p className="m-0 py-2.5 text-muted-foreground">Vercel would not say.</p>
        ) : (
          <>
            <Fact k="Acted">{compact(f.total)}</Fact>
            <Fact k="Addresses stopped">{compact(f.blockingIps)}</Fact>
            <Fact k="Addresses asked to prove themselves">{compact(f.challengingIps)}</Fact>
            {Object.entries(f.byAction).map(([k, v]) => (
              <Fact key={k} k={k.charAt(0).toUpperCase() + k.slice(1)}>
                {compact(v)}
              </Fact>
            ))}
          </>
        )}
      </LookDetail>
      <LookDetail title="Addresses">
        {d.domains.map((x) => (
          <Fact key={x.name} k={x.name}>
            {x.redirect !== null
              ? `Goes to ${x.redirect}`
              : !x.verified
                ? 'Not verified'
                : x.misconfigured === true
                  ? 'Set up wrong'
                  : 'Works'}
          </Fact>
        ))}
        {d.framework !== null && <Fact k="Built with">{d.framework}</Fact>}
      </LookDetail>
    </>
  )
}
