import { createFileRoute, notFound } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { Ago, Until, When } from '../components/ago'
import { VercelDeploys } from '../components/apps/offbox-deploys'
import { PLATFORM_ICONS } from '../components/apps/platform-icons'
import { AppIcon } from '../components/controls'
import { GuardedAwait } from '../components/error'
import { OutIcon } from '../components/out-icon'
import { PlaceHead, WayUp } from '../components/place-head'
import { Details } from '../components/service/detail'
import { BoardsSkeleton } from '../components/skeleton'
import { Button } from '../components/ui/button'
import { ArrowUpRight as ArrowUpRightIcon } from '../components/ui/signs'
import { Dot, type DotState } from '../components/viz'
import { cn } from '../lib/cn'
import type { ExternalApp, PagesDetail, SiteState, VercelDetail } from '../lib/external-apps'
import { compact, DASH } from '../lib/format'
import { known } from '../lib/known'
import { SIDE, SIDES } from '../look/app-facts'
import { MissingPage } from '../look/failed'
import { either, LOOK } from '../look/on'
import { DETAIL_ROW, Detail, DetailRow } from '../look/shapes'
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
  component: () => <Site />,
  notFoundComponent: either(
    () => (
      <PlaceHead page="apps:apps" sub="Not found">
        Neither GitHub Pages nor Vercel has a site by that name now.
      </PlaceHead>
    ),
    MissingPage,
  ),
})

const HOW: Record<SiteState, readonly [DotState, string]> = {
  live: ['ok', 'Live'],
  building: ['run', 'Building'],
  failed: ['bad', 'The last publish failed'],
  unknown: ['off', 'Not known'],
}

const Site = either(OffboxSite, LookSite)

function OffboxSite() {
  const { site, detail } = Route.useLoaderData()
  const [dot, says] = HOW[site.state]
  return (
    <>
      <PlaceHead
        page="apps:apps"
        sub={site.name}
        aside={
          <Button asChild>
            <a href={`https://${site.host}`} target="_blank" rel="noreferrer">
              Open <ArrowUpRightIcon />
            </a>
          </Button>
        }
      >
        <span className="inline-flex items-center gap-2">
          <Dot state={dot} /> {says}
        </span>
        {site.description !== null && site.description !== '' && (
          <span className="basis-full">{site.description}</span>
        )}
      </PlaceHead>

      <Details>
        <About site={site} />
        <GuardedAwait
          resetKey={site.id}
          promise={detail}
          fallback={<BoardsSkeleton spans={[12]} />}
        >
          {(d) =>
            d === null ? (
              <p className="text-muted-foreground">{site.platform} did not answer.</p>
            ) : d.kind === 'pages' ? (
              <Pages site={site} d={d.detail} />
            ) : (
              <Vercel d={d.detail} />
            )
          }
        </GuardedAwait>
      </Details>
    </>
  )
}

/** What it is and who keeps it. */
function About({ site }: { site: ExternalApp }) {
  return (
    <Detail title="Site">
      {site.warnings.map((w) => (
        <div key={w} className={DETAIL_ROW}>
          <span className={cn('inline-flex items-center gap-2', LOOK && 'text-bad')}>
            {!LOOK && <Dot state="warn" />} {w}
          </span>
        </div>
      ))}
      <DetailRow k="Address">
        <a href={`https://${site.host}`} target="_blank" rel="noreferrer">
          {site.host}
        </a>
      </DetailRow>
      <DetailRow k="Kept by">
        <a
          href={site.dashboardUrl}
          target="_blank"
          rel="noreferrer"
          className={cn('inline-flex items-center gap-1.5', LOOK && 'align-middle')}
        >
          {PLATFORM_ICONS[site.platform]} {site.platform} <OutIcon />
        </a>
      </DetailRow>
      <DetailRow k="Code">
        {site.repo === null ? (
          DASH
        ) : (
          <a href={`https://github.com/${site.repo}`} target="_blank" rel="noreferrer">
            {site.repo} <OutIcon />
          </a>
        )}
      </DetailRow>
      <DetailRow k="Last published">
        {site.deployed === null ? DASH : <When at={site.deployed.at} />}
      </DetailRow>
      {/* The new head has it, large. */}
      {!LOOK && (
        <DetailRow k="Picture">
          <AppIcon
            name={site.id}
            hasIcon={(site as { hasIcon?: boolean }).hasIcon ?? true}
            size={28}
          />
        </DetailRow>
      )}
    </Detail>
  )
}

/** The same in the new look: its head with its picture, what it did at the left, what it is at the right. */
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

const Pages = ({ site, d }: { site: ExternalApp; d: PagesDetail }) => (
  <>
    <PagesHow d={d} />
    <PagesChanges site={site} d={d} />
  </>
)

function PagesHow({ d }: { d: PagesDetail }) {
  const c = d.certificate
  return (
    <Detail title="How it is published">
      <DetailRow k="Built by">
        {d.buildType === 'workflow'
          ? 'A GitHub workflow'
          : d.buildType === 'legacy'
            ? 'GitHub, from a branch'
            : DASH}
      </DetailRow>
      <DetailRow k="From">
        {d.source === null ? DASH : <code>{`${d.source.branch} ${d.source.path}`}</code>}
      </DetailRow>
      <DetailRow k="Always over HTTPS">{d.httpsEnforced ? 'Yes' : 'No'}</DetailRow>
      <DetailRow k="Certificate">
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
      </DetailRow>
    </Detail>
  )
}

function PagesChanges({ site, d }: { site: ExternalApp; d: PagesDetail }) {
  return (
    <Detail title="What changed">
      {d.deploys.length === 0 && (
        <p className="m-0 py-2.5 text-muted-foreground">GitHub has none.</p>
      )}
      {d.deploys.map((x) => (
        <div key={`${x.at}${x.sha ?? ''}`} className={DETAIL_ROW}>
          <span className="min-w-0">
            {/* Published is what is expected; anything else is the news. */}
            {x.state === 'deployed' || (LOOK && x.state === 'success') ? (
              'Published'
            ) : LOOK ? (
              <span className="text-bad">{x.state === 'failure' ? 'Failed' : x.state}</span>
            ) : (
              x.state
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
    </Detail>
  )
}

const Vercel = ({ d }: { d: VercelDetail }) => (
  <>
    <VercelVisitors d={d} />
    <VercelRest d={d} />
    <VercelDeploys d={d} />
  </>
)

function VercelVisitors({ d }: { d: VercelDetail }) {
  return (
    <Detail title="Visitors">
      {d.analytics === null ? (
        <p className="m-0 py-2.5 text-muted-foreground">
          Counting is off for this site at Vercel (Web Analytics).
        </p>
      ) : (
        d.analytics.map((a) => (
          <DetailRow key={a.days} k={`Last ${String(a.days)} days`}>
            {compact(a.visitors)} visitors, {compact(a.pageviews)} pages
          </DetailRow>
        ))
      )}
    </Detail>
  )
}

function VercelRest({ d }: { d: VercelDetail }) {
  const f = d.firewall
  return (
    <>
      <Detail title="Firewall, last 24 hours">
        {f === null ? (
          <p className="m-0 py-2.5 text-muted-foreground">Vercel would not say.</p>
        ) : (
          <>
            <DetailRow k="Acted">{compact(f.total)}</DetailRow>
            <DetailRow k="Addresses stopped">{compact(f.blockingIps)}</DetailRow>
            <DetailRow k="Addresses asked to prove themselves">
              {compact(f.challengingIps)}
            </DetailRow>
            {Object.entries(f.byAction).map(([k, v]) => (
              <DetailRow key={k} k={LOOK ? k.charAt(0).toUpperCase() + k.slice(1) : k}>
                {compact(v)}
              </DetailRow>
            ))}
          </>
        )}
      </Detail>
      <Detail title="Addresses">
        {d.domains.map((x) => (
          <DetailRow key={x.name} k={x.name}>
            {x.redirect !== null
              ? `Goes to ${x.redirect}`
              : !x.verified
                ? 'Not verified'
                : x.misconfigured === true
                  ? 'Set up wrong'
                  : 'Works'}
          </DetailRow>
        ))}
        {d.framework !== null && <DetailRow k="Built with">{d.framework}</DetailRow>}
      </Detail>
    </>
  )
}
