import type { ReactNode } from 'react'
import type { AccessWindow } from '../../lib/access-window'
import type { AppTabData } from '../../lib/operation-types'
import { LookOverviewSoon, TabSoon } from '../../look/app-soon'
import { either, LOOK } from '../../look/on'
import { GuardedAwait } from '../error'
import { ServiceLogs } from '../logs'
import { BlockSkeleton, BoardsSkeleton, StripSkeleton } from '../skeleton'
import { Access } from './access'
import { Database } from './database'
import { Deployments } from './deployments'
import { LookOverview } from './look/overview'
import { Overview } from './overview'
import { Secrets } from './secrets'
import { Settings } from './settings'
import type { LoaderData } from './shared'
import { Tasks } from './tasks'
import { Variables } from './variables'
import { Vpn } from './vpn'

// Apps › <name>: one view per tab, as a record keyed by the tab data's
// `kind`, the way a dashboard module's `views` are keyed by its tab ids
// (lib/modules/tabs.ts). A kind without a view is a compile error here, not a
// blank page.
//
// A streamed tab renders behind its skeleton once the loader's `tabData`
// settles; an inline one (settings, logs) reads nothing from it and renders
// at once.

const First = either(Overview, LookOverview)

type Kind = AppTabData['kind']
type TabData<K extends Kind> = Extract<AppTabData, { kind: K }>

/** What every tab may read beside its own data: the page's frame and its one write. */
type AppTabContext = {
  frame: NonNullable<LoaderData>
  range: AccessWindow
  /** Saves a field of the registry entry; the page shows a refusal above the tabs. */
}

type Streamed<K extends Kind> = {
  fallback: ReactNode
  render: (data: TabData<K>, ctx: AppTabContext) => ReactNode
}
type Inline = { fallback: null; render: (ctx: AppTabContext) => ReactNode }

type Inlined = 'settings' | 'logs'

export const APP_TAB_VIEWS: { [K in Kind]: K extends Inlined ? Inline : Streamed<K> } = {
  overview: {
    fallback: LOOK ? (
      <LookOverviewSoon />
    ) : (
      <>
        <BlockSkeleton h={86} />
        <BoardsSkeleton spans={[4, 4, 4]} />
      </>
    ),
    render: (d, { frame }) => <First frame={frame} d={d} />,
  },
  deployments: {
    fallback: either(
      <BlockSkeleton h={420} />,
      <TabSoon lines={6} parts={[{ title: 'Put live', rows: 3 }]} />,
    ),
    render: (td, { frame }) => <Deployments frame={frame} td={td} />,
  },
  database: {
    fallback: either(
      <>
        <StripSkeleton count={6} />
        <BoardsSkeleton spans={[4, 4, 4]} />
      </>,
      <TabSoon
        numbers={6}
        parts={[
          { title: 'Connection', rows: 5 },
          { title: 'Beside the others', h: 100 },
        ]}
      />,
    ),
    render: (td, { frame }) => <Database app={frame.app} data={td.database} />,
  },
  vpn: {
    fallback: either(
      <>
        <StripSkeleton count={4} />
        <BoardsSkeleton spans={[6, 6]} />
      </>,
      <TabSoon
        numbers={4}
        parts={[
          { title: 'How it is set up', rows: 3 },
          { title: 'What this protects', rows: 3 },
        ]}
      />,
    ),
    render: (td, { frame }) => <Vpn app={frame.app} data={td.vpn} />,
  },
  tasks: {
    fallback: either(
      <BlockSkeleton h={300} />,
      <TabSoon parts={[{ title: 'On a schedule', rows: 4 }]} />,
    ),
    render: (td, { frame }) => <Tasks app={frame.app} td={td} />,
  },
  access: {
    fallback: either(
      <>
        <StripSkeleton count={4} />
        <BoardsSkeleton spans={[12, 6, 6]} />
      </>,
      <TabSoon
        numbers={4}
        parts={[
          { title: 'Where from', h: 360 },
          { title: 'Countries', rows: 3 },
        ]}
      />,
    ),
    render: (td, { frame, range }) => (
      <Access
        name={frame.app.name}
        hostname={frame.app.effectiveHostname}
        stage={frame.app.stage}
        access={td.access}
        range={range}
      />
    ),
  },
  settings: {
    fallback: null,
    render: ({ frame }) => (
      <Settings
        app={frame.app}
        readOnly={frame.app.managedInNix}
        takenHostnames={frame.takenHostnames}
        reservedLabels={frame.reservedLabels}
      />
    ),
  },
  variables: {
    fallback: either(
      <BlockSkeleton h={300} />,
      <TabSoon parts={[{ title: 'Plain values', rows: 3 }]} />,
    ),
    render: (td, { frame }) => (
      <Variables
        app={frame.app}
        vars={td.vars}
        readOnly={frame.app.managedInNix}
        secrets={td.secrets}
      />
    ),
  },
  secrets: {
    fallback: either(<BlockSkeleton h={400} />, <TabSoon lines={8} />),
    render: (td, { frame }) => (
      <Secrets
        app={frame.app.name}
        env={td.env}
        hasSecretsFile={frame.app.operatorSecrets}
        secrets={td.secrets}
      />
    ),
  },
  // Grafana renders these and does its own querying, so tabData is not read
  // here. No Panel around it: you are
  // already on the Logs tab, so a box captioned "Logs" inside it is a second
  // label for the same thing.
  logs: {
    fallback: null,
    render: ({ frame }) => (
      <ServiceLogs
        source={{ container: `app-${frame.app.name}` }}
        title={`${frame.app.name} logs`}
      />
    ),
  },
}

/**
 * The open tab's body. The casts are the one place TS cannot follow: it does
 * not pair a key of the record with its own value's type, so the settled
 * data is handed to the view its `kind` names.
 */
export function TabBody({
  tab,
  tabData,
  resetKey,
  ctx,
}: {
  tab: Kind
  tabData: Promise<AppTabData>
  /** What un-errors a failed body: anything that makes the loader hand over a fresh promise. */
  resetKey: string
  ctx: AppTabContext
}) {
  const view = APP_TAB_VIEWS[tab]
  if (view.fallback === null) return (view as Inline).render(ctx)
  const render = view.render as (d: AppTabData, c: AppTabContext) => ReactNode
  const body = (
    <GuardedAwait resetKey={resetKey} promise={tabData} fallback={view.fallback}>
      {(td) => (td.kind !== tab ? null : render(td, ctx))}
    </GuardedAwait>
  )
  // The row of tabs has a line of its own: what could not be read needs no second one under it.
  return LOOK ? (
    <div className="[&_[data-broke]>div]:mt-0 [&_[data-broke]>div]:border-t-0 [&_[data-broke]>div]:pt-0">
      {body}
    </div>
  ) : (
    body
  )
}
