import { Link } from '@tanstack/react-router'
import { type ReactNode, useMemo, useRef } from 'react'
import { OwnList, SiteNotes } from '../../components/apps/own-list'
import { siteSays, useList, useView } from '../../components/apps/use-list'
import { useEdges } from '../../components/edges'
import { FrontBoards } from '../../components/modules/app-boards'
import { elsewhere, says as stands } from '../../components/placed/says'
import { usePlaced } from '../../components/placed/use-placed'
import { appTo, serviceTo } from '../../components/shell/open'
import { TAB, TAB_ON, TAB_ROW } from '../../components/tabs'
import { Button } from '../../components/ui/button'
import { Find } from '../../components/ui/find'
import { Picker } from '../../components/ui/picker'
import { GROUPS, type GroupId, groupsOf, isGroup, type Says } from '../../lib/app-groups'
import type { AppListData } from '../../lib/apps/replies'
import { client } from '../../lib/client'
import { cn } from '../../lib/cn'
import { folderOf } from '../../lib/folders'
import { homeComputer } from '../../lib/home-computer'
import { markOf } from '../../lib/marks'
import type { ModuleSwitch } from '../../lib/module-switch'
import { AppPicture } from '../dots'
import { many } from '../facts'
import { idOf, pictureOf } from '../mark'
import { NAMED } from '../menu'
import { ALL, Open, Part } from '../part'
import { AppRow, AppTile, Shot, type Thing } from './tile'

// Every app of the home: a picture, what it is, and where it runs. A row of groups over them narrows
// the page, and "As a list" says more of each.

const GRID =
  'm-0 grid list-none grid-cols-1 p-0 rail:grid-cols-2 rail:gap-x-6 rail:gap-y-[26px] rail:@min-[44rem]/page:grid-cols-3 rail:@min-[60rem]/page:grid-cols-4'
/** Your own as they look when they are open. */
const SHOTS =
  'm-0 grid list-none grid-cols-2 gap-x-3.5 gap-y-[26px] p-0 rail:gap-x-6 @min-[44rem]/page:grid-cols-3 @min-[60rem]/page:grid-cols-4'

export function LookApps({
  group,
  list,
  switches,
}: {
  group: GroupId | null
  list: AppListData
  switches: ModuleSwitch[]
}) {
  const all = useList({ group, list, switches })
  const { q, setQ, asked, met, show, setShow, only, own, sites, found, said, line } = all
  const [view, setView] = useView()
  const { placed } = usePlaced()
  const home = homeComputer()

  const mine: Thing[] = [
    ...own.map(
      (a): Thing => ({
        key: `app ${a.name}`,
        to: appTo(a.name),
        name: a.name,
        about: a.description,
        where: home,
        says: said(a),
        href: a.stage === 'off' || a.isNew ? null : `https://${a.hostname}`,
        picture: (size) => <AppPicture id="" name={a.name} size={size} />,
        shot: a.shot === null ? null : client.picture(`deploy-shot/${a.name}?v=${a.shot}`),
      }),
    ),
    ...sites.map((e): Thing => {
      const says = siteSays(e)
      return {
        key: `site ${e.id}`,
        to: { to: '/apps/offbox/$id', params: { id: e.id } },
        name: e.name,
        about: e.description ?? 'Site',
        where: e.platform,
        says: says.says === 'Site' ? null : says,
        href: `https://${e.host}`,
        picture: (size) => <AppPicture id="" name={e.name} size={size} />,
        shot: null,
      }
    }),
  ]
  const services = found.map((s): Thing & { group: GroupId } => ({
    key: s.id,
    group: s.group,
    to: serviceTo(s.id),
    name: s.name,
    about: line(s),
    where: home,
    says: s.state,
    href: s.href,
    picture: (size) => (
      <AppPicture id={pictureOf(idOf(markOf(s.id, s.logo) ?? s.id))} name={s.name} size={size} />
    ),
    shot: null,
  }))
  const others = placed.filter(elsewhere).map((p): Thing & { group: GroupId } => {
    const folder = folderOf(p.app)
    const now = stands(p)
    return {
      key: `${p.app} on ${p.computer}`,
      group: isGroup(folder?.category) ? folder.category : 'household',
      to: { to: '/computers/$id', params: { id: p.computer } },
      name: p.name,
      about: folder?.about.replace(/\.$/, '') ?? '',
      where: p.computerName,
      says:
        now.dot === 'ok'
          ? null
          : {
              dot: now.dot === 'off' ? null : now.dot,
              says: p.now === 'off' ? 'Off' : p.reached ? now.words : 'Asleep or off',
            },
      href: null,
      picture: (size) => <AppPicture id={p.app} name={p.name} size={size} />,
      shot: null,
    }
  })
  const rest = [...services, ...others.filter((o) => met(o.name, o.about, o.where))]
  // What the row counts does not move while somebody looks for one.
  const counts = useMemo(() => {
    const n = new Map<GroupId, number>([['yours', list.apps.length + list.external.length]])
    for (const { group: g } of [...all.services, ...others]) n.set(g, (n.get(g) ?? 0) + 1)
    return n
  }, [list, all.services, others])
  const total = [...counts.values()].reduce((a, b) => a + b, 0)
  const works = ({ says }: { says: Says | null }) => says === null || says.says !== 'Off'
  const quiet = all.services.filter((s) => s.state?.dot === 'bad')
  const running =
    total -
    list.apps.filter((a) => a.stage === 'off' || a.isNew).length -
    all.services.filter((s) => !works({ says: s.state })).length -
    quiet.length -
    placed.filter((p) => elsewhere(p) && p.now !== 'runs').length
  const at = new Set([home, ...placed.filter(elsewhere).map((p) => p.computerName)]).size

  const shown = (g: GroupId): Thing[] => (g === 'yours' ? mine : rest.filter((t) => t.group === g))
  const flat = all.groups.flatMap((g) => shown(g.id))
  const notes =
    asked === '' && show === 'all' && group !== null && group !== 'yours' ? [] : list.offboxStatus
  const pick = (group === 'yours' || (group === null && show !== 'all')) && only.length > 1 && (
    <Picker
      aria-label="Which of yours"
      look="words"
      value={show}
      onChange={(v) => setShow(v as typeof show)}
      options={only}
    />
  )

  return (
    <>
      <AppsTop
        find={<Find label="Find an app" value={q} onChange={setQ} />}
        line={
          <>
            {running === 0
              ? 'None is running.'
              : `${many(running, 'is', 'are')} running on ${at === 1 ? home : `${String(at)} computers`}.`}
            {quiet.length > 0 && (
              <span className="text-bad">
                {' '}
                {quiet.length === 1
                  ? `${quiet[0]?.name ?? 'One'} does not answer.`
                  : `${String(quiet.length)} do not answer.`}
              </span>
            )}
          </>
        }
      />
      <Groups
        group={group}
        groups={groupsOf(all.modules)}
        counts={counts}
        total={total}
        end={
          <>
            {pick}
            <button
              type="button"
              className={cn(ALL, view === 'grid' && 'max-rail:hidden')}
              onClick={() => setView(view === 'grid' ? 'list' : 'grid')}
            >
              {view === 'grid' ? 'As a list' : 'As pictures'}
            </button>
          </>
        }
      />
      {flat.length === 0 ? (
        <Nothing asked={q.trim()} />
      ) : view === 'list' ? (
        <div className="flex flex-col gap-10">
          {all.groups.map((g) => {
            const its = shown(g.id)
            if (its.length === 0) return null
            return (
              <Part
                key={g.id}
                title={g.label}
                aside={String(its.length)}
                place={g.id === 'yours' ? 'apps/yours#Apps' : `apps/${g.id}#Apps`}
              >
                {g.id === 'yours' ? (
                  <div className="mt-2">
                    <OwnList apps={own} sites={sites} said={said} />
                  </div>
                ) : (
                  <ul
                    aria-label={g.label}
                    className="@container/table m-0 mt-3 list-none border-line border-b p-0"
                  >
                    {its.map((t) => (
                      <AppRow key={t.key} thing={t} />
                    ))}
                  </ul>
                )}
              </Part>
            )
          })}
        </div>
      ) : group === 'yours' && mine.some((t) => t.shot !== null) ? (
        <ul className={SHOTS} data-place="apps/yours#Apps">
          {mine.map((t) => (
            <Shot key={t.key} thing={t} />
          ))}
        </ul>
      ) : (
        <ul className={GRID} data-place={`apps/${group ?? 'yours'}#Apps`}>
          {flat.map((t) => (
            <AppTile key={t.key} thing={t} />
          ))}
        </ul>
      )}
      {(group === null || group === 'yours') && asked === '' && show === 'all' && (
        <div className="mt-8 empty:hidden">
          <SiteNotes notes={notes} />
        </div>
      )}
      {group !== null && asked === '' && (
        <div className="mt-10 flex flex-col gap-10 empty:hidden">
          <FrontBoards place={group} />
        </div>
      )}
    </>
  )
}

/** The head of the page: on a phone the field and the button stand under its title. */
function AppsTop({ line, find }: { line: ReactNode; find?: ReactNode }) {
  return (
    <header className="mb-[30px] flex items-end justify-between gap-x-6 gap-y-5 max-rail:mb-6 max-rail:flex-col max-rail:items-stretch">
      <div className="min-w-0">
        <h1 data-page-title className="m-0 -ml-[0.05em] text-foreground text-title">
          {NAMED.apps}
        </h1>
        <p className="mt-2 mb-0 min-h-[1lh] text-muted-foreground text-state">{line}</p>
      </div>
      <div data-place="apps#Search" className="flex flex-none items-center gap-2.5">
        {find}
        <Button asChild className={find === undefined ? 'max-rail:ml-auto' : ''}>
          <Link to="/catalog">Add an app</Link>
        </Button>
      </div>
    </header>
  )
}

/** All, or one group: an address each, with how many it has. On a phone they scroll. */
function Groups({
  group,
  groups,
  counts,
  total,
  end,
}: {
  group: GroupId | null
  groups: readonly { id: GroupId; label: string }[]
  counts: ReadonlyMap<GroupId, number>
  total: number
  end: ReactNode
}) {
  const nav = useRef<HTMLElement>(null)
  const edges = useEdges(nav, `[data-tab="${group ?? 'all'}"]`)
  const tabs = [
    { id: null, label: 'All', n: total },
    ...groups.map((g) => ({ ...g, n: counts.get(g.id) ?? 0 })),
  ]
  return (
    <div className="relative mb-7 flex items-start gap-6 shadow-[inset_0_-1px_0_var(--line)] max-rail:-mr-5 max-rail:mb-3">
      <nav
        ref={nav}
        onScroll={edges.onScroll}
        aria-label="Which apps"
        className={cn(TAB_ROW, 'mb-0 shadow-none max-rail:mr-0', edges.className)}
      >
        {tabs.map((g) => (
          <Link
            key={g.label}
            to="/apps"
            // The chosen one pressed again is All again.
            search={g.id === null || g.id === group ? {} : { tab: g.id }}
            replace
            activeProps={{}}
            data-tab={g.id ?? 'all'}
            aria-current={g.id === group ? 'page' : undefined}
            className={cn(TAB, 'gap-1', g.id === group && TAB_ON)}
          >
            {g.label}
            <span className="text-muted-foreground">{g.n}</span>
          </Link>
        ))}
      </nav>
      <span className="flex flex-none items-baseline gap-5 text-note leading-5 max-rail:pr-5">
        {end}
      </span>
    </div>
  )
}

function Nothing({ asked }: { asked: string }) {
  return (
    <div className="max-w-[34rem] pt-2">
      <h2 className="m-0 text-section">
        {asked === '' ? 'Nothing is here yet' : `No app called “${asked}”`}
      </h2>
      <p className="m-0 mt-1 mb-4 text-pretty text-muted-foreground text-ui">
        {asked === ''
          ? 'Add one you made, or one that is ready to use.'
          : 'It may be one you can add.'}
      </p>
      <Button asChild variant="outline">
        <Link to="/catalog">Look at what you can add</Link>
      </Button>
    </div>
  )
}

/** The page before its apps are known: its shape in open dots. */
export function LookAppsSoon() {
  return (
    <>
      <AppsTop
        line={<Open w={210} h={12} className="mt-1.5" />}
        find={<Open w={220} h={36} className="max-rail:w-full! max-rail:flex-1" />}
      />
      <div
        aria-hidden="true"
        className="mb-7 flex gap-[22px] overflow-hidden pb-[11px] shadow-[inset_0_-1px_0_var(--line)] max-rail:mb-3"
      >
        {[{ id: 'all', label: 'All' }, ...GROUPS.slice(0, 6)].map((g) => (
          <span key={g.id} className="flex-none text-ui text-muted-foreground">
            {g.label}
          </span>
        ))}
      </div>
      <ul className={GRID} aria-hidden="true">
        {Array.from({ length: 12 }, (_, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: they are all the same.
          <li key={i} className="flex items-center gap-4 max-rail:min-h-[88px]">
            <Open w={64} h={64} className="flex-none" />
            <span className="grid min-w-0 flex-1 gap-2">
              <Open w="58%" h={12} />
              <Open w="80%" h={12} />
              <Open w="36%" h={12} />
            </span>
          </li>
        ))}
      </ul>
    </>
  )
}
