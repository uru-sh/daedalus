import { Link } from '@tanstack/react-router'
import { ChevronLeftIcon, ChevronRightIcon } from 'lucide-react'
import { Fragment, type ReactNode, useMemo } from 'react'
import { type Page, pagesOf, placeOf } from '../lib/places'
import { pictureOf } from '../look/mark'
import { LOOK } from '../look/on'
import { HowItIs } from '../look/server/how'
import { ThingTitle } from '../look/thing-title'
import { Crumbs, PageHead } from './page'
import { ServiceSettingsButton } from './service-settings'
import { ItemRows } from './shell/item-rows'
import { type At, openOf } from './shell/open'
import { useDown, useModules } from './tab-status'
import { TabBar } from './tabs'
import { isAlone, useOwn } from './this-computer/own'
import { Dot } from './viz'

type Rest = {
  /** The page's actions, right of the title. */
  aside?: ReactNode
  /** A picture beside the whole head. */
  mark?: ReactNode
  /** The line under the title: how it is. */
  children?: ReactNode
}

const useOpenAt = (at: At) => {
  const modules = useModules()
  const alone = isAlone(useOwn())
  const key = JSON.stringify(at)
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` is what `at` says.
  return useMemo(() => openOf(at, modules, alone), [key, modules, alone])
}

/** The line of a page that has no words of its own. */
const LINES: Record<string, string> = {
  '/computers/roles': 'What each one does for the others.',
  '/computers/tools': 'Programs for the command line, and which computer has them.',
  '/computers/manage': 'Who may come in, and how a new one does.',
}

/** The way up, from the map: `‹ Server`. */
export function WayUp({ at }: { at: At }) {
  const { up, place } = useOpenAt(at)
  if (up.length === 0 || (LOOK && place.id === 'home')) return null
  return (
    <Crumbs>
      {up.map((u, i) => (
        <Fragment key={u.label}>
          {i > 0 && <ChevronRightIcon aria-hidden="true" className="text-faint" />}
          <Link {...u.to} activeProps={{}}>
            {i === 0 && <ChevronLeftIcon aria-hidden="true" />}
            {u.label}
          </Link>
        </Fragment>
      ))}
    </Crumbs>
  )
}

/**
 * What is inside the open thing: on its first page of a phone, and in the new look a row of tabs on
 * each of its pages. Home's own pages are in the menu.
 */
export function Inside({ at }: { at: At }) {
  const open = useOpenAt(at)
  if (LOOK) {
    const rows = open.thing?.rows ?? []
    if (rows.length < 2 || open.place.id === 'home') return null
    return (
      <TabBar
        tabs={rows.map(({ id, label }) => ({ id, label }))}
        active={rows.find((r) => r.on)?.id ?? ''}
        linkTo={(id) => rows.find((r) => r.id === id)?.to ?? { to: '/' }}
      />
    )
  }
  if (!open.root || open.thing === null) return null
  return <ItemRows rows={open.thing.rows} />
}

/**
 * The head of a page inside a thing, an app or a machine: the way up, the item's name, or the
 * thing's own on its first page.
 */
export function ThingHead({ at, title, aside, children }: Rest & { at: At; title?: ReactNode }) {
  const open = useOpenAt(at)
  if (LOOK && title === undefined && (at.kind === 'app' || at.kind === 'service'))
    return (
      <>
        <WayUp at={at} />
        <ThingTitle
          face={at.kind === 'app' ? { app: at.name, whose: 'own' } : { app: pictureOf(at.id) }}
          name={open.title}
          line={children}
          aside={aside}
        />
        <Inside at={at} />
      </>
    )
  return (
    <>
      <WayUp at={at} />
      <PageHead title={title ?? open.title} sub={!open.root} aside={aside}>
        {children}
      </PageHead>
      <Inside at={at} />
    </>
  )
}

/**
 * The head of a page of the map: the way up, the item's name, its settings, and the row of the
 * item's pages. `page` is the page's key (lib/places.ts), from the route's own data, so the head and
 * what is under it change together. `sub` names a page under that one.
 */
export function PlaceHead({
  page,
  sub,
  aside,
  mark,
  everything,
  children,
}: Rest & { page: string; sub?: string; everything?: boolean }) {
  const modules = useModules()
  const at: At = { kind: 'page', key: page, ...(sub === undefined ? {} : { sub }) }
  const open = useOpenAt(at)
  const pages = useMemo(() => pagesOf(placeOf(page)[1], modules), [page, modules])
  const down = useDown(pages, modules)
  const fronts = sub === undefined ? (pages.find((p) => p.key === page)?.fronts ?? []) : []
  const byKey = new Map(pages.map((p): [string, Page] => [p.key, p]))
  const first = open.up.length === 0
  const acts =
    aside === undefined && fronts.length === 0 ? undefined : (
      <>
        {aside}
        <ServiceSettingsButton ids={fronts} />
      </>
    )
  const home = LOOK && open.thing?.place === false
  return (
    <>
      <WayUp at={at} />
      {home ? (
        <ThingTitle
          face={{ computer: 'server' }}
          name={open.title}
          line={
            <>
              {children}
              {/* Where the page has nothing to say of itself, how the computer is. */}
              <span className="[span:not(:empty)~&]:hidden">
                <HowItIs />
              </span>
            </>
          }
          aside={acts}
        />
      ) : (
        <PageHead
          title={open.title}
          sub={!first}
          place={first}
          mark={mark}
          everything={everything}
          aside={acts}
        >
          {children ?? (LOOK && LINES[page])}
        </PageHead>
      )}
      {LOOK && <Inside at={at} />}
      {sub === undefined && pages.length > 1 && (
        <TabBar
          tabs={pages.map((p) => ({
            id: p.key,
            label: p.label,
            muted: p.off === true,
            extra: down([p]) ? (
              <Dot state="bad" label="not answering" title="Nothing answered in the last minutes" />
            ) : undefined,
          }))}
          active={page}
          under={open.thing !== null}
          linkTo={(key) => byKey.get(key)?.to ?? { to: '/' }}
        />
      )}
      {!LOOK && <Inside at={at} />}
    </>
  )
}
