import type { ReactNode } from 'react'
import { useState } from 'react'
import type { HomeApp, OwnHome } from '../../host/controller/generated'
import { cn } from '../../lib/cn'
import { FirstPage } from '../../look/access/first'
import { either, LOOK } from '../../look/on'
import { addHomeAppFn, fetchOwnHomeFn } from '../../server/home'
import { AddressRow } from '../address/row'
import { type Has, useAddresses } from '../address/use-addresses'
import { LINE, Meet, useMeeting } from '../device/manage/meet'
import { SecondFolders } from '../files/beside'
import { ItsFiles } from '../files/its-files'
import { FIRST, LeftBehind } from '../files/left'
import { WhereFilesGo } from '../files/pick'
import { AppsRoom, hasRoom } from '../files/room'
import { asksWhere, disksSent, type Picked, pickedOf } from '../files/words'
import { IconTile } from '../icon-tile'
import { HAS_SESSION } from '../in-browser'
import { answersOf, asksWith, othersWait, type Said, takes } from '../placed/asks'
import { AnswerAnew, Questions } from '../placed/questions'
import { useLiveValue } from '../poll'
import { ERROR_NOTE } from '../settings/shared'
import { Button } from '../ui/button'
import { useAction } from '../use-action'
import { Elsewhere } from './elsewhere'
import { Models } from './models'
import { opensAt, sharedProblem, sizeOf } from './words'

/** While something is on its way, and while nothing is. */
const SOON_MS = 1_500
const QUIET_MS = 15_000

export function OwnHomePage({ first }: { first: OwnHome }) {
  const [told, setTold] = useState(first)
  const home = useLiveValue(
    told,
    () => fetchOwnHomeFn(),
    (h) => (h.apps.some((a) => a.is === 'coming') ? SOON_MS : QUIET_MS),
    () => true,
  )
  const { m, set } = useMeeting(true)
  const has = useAddresses()
  // A server is looked at from another computer.
  const here = home.server ? home.computer : home.mac ? 'this Mac' : 'this computer'
  const Page = home.server ? 'div' : 'main'
  const runs = home.apps.some((a) => a.is === 'runs')
  const begun = home.apps.some((a) => a.is !== 'off')
  const all = [...home.apps.flatMap((a) => a.libraries), ...home.left]
  const stops = home.stops ?? sharedProblem(home.apps)
  const parts = (
    <>
      <Part wide title={begun ? 'Your apps' : 'Pick your first app'}>
        {stops !== null && (
          <p className={cn(ERROR_NOTE, 'wrap-anywhere', either('', 'mb-3'))}>{stops}</p>
        )}
        <ul className={cn('m-0 list-none p-0', either('', 'border-line border-b'))}>
          {home.apps.map((app) => (
            <AppRow key={app.id} app={app} home={home} above={stops} has={has} onTold={setTold} />
          ))}
        </ul>
      </Part>

      {home.disks !== null && hasRoom(home.disks, all) && (
        <Part title="Room for your apps">
          <AppsRoom disks={home.disks} libraries={all} />
        </Part>
      )}

      {home.beside.length > 0 && (
        <Part title="A second folder">
          <SecondFolders beside={home.beside} names={home.apps} />
        </Part>
      )}

      {home.left.length > 0 && (
        <Part title="What removed apps left">
          <LeftBehind
            libraries={home.left}
            computer={FIRST}
            path="/"
            onAsked={() => fetchOwnHomeFn().then(setTold)}
          />
        </Part>
      )}

      {home.models !== null && (
        <Part title="AI models">
          <Models at={home.models} onTold={setTold} />
        </Part>
      )}

      {HAS_SESSION && (
        <Part title="On your phone">
          {m === null ? (
            <p className={LINE}>One moment</p>
          ) : m.on ? (
            <Meet now={m.now} set={set} />
          ) : (
            <p className={LINE}>
              A phone is added over the internet, and this computer does not reach it now. It is
              tried again by itself.
            </p>
          )}
        </Part>
      )}

      {HAS_SESSION && !home.server && (
        <Part title="Your other computers">
          <Elsewhere home={home} has={has} />
        </Part>
      )}
    </>
  )
  const you = (
    <Button asChild variant="outline">
      <a href="/access">You</a>
    </Button>
  )
  if (LOOK)
    return (
      <FirstPage
        home={home}
        here={here}
        runs={runs}
        stops={stops !== null}
        acts={home.server ? null : you}
      >
        {parts}
      </FirstPage>
    )
  return (
    <Page
      className={
        home.server
          ? 'max-w-[42rem]'
          : 'mx-auto min-h-dvh w-full max-w-[42rem] bg-background px-6 py-14 text-foreground max-rail:px-5 max-rail:py-8'
      }
      data-place="start#Your home"
    >
      <header className="flex items-start gap-4">
        <img src="/icon.svg" alt="" className="size-12 flex-none" />
        <div className="min-w-0 flex-1">
          <h1 className="m-0 break-words text-sub">{home.computer}</h1>
          <p className="m-0 mt-1 text-body text-muted-foreground" data-only-here>
            This lives only on {here}. If it breaks, what you keep here is gone.
          </p>
        </div>
        {!home.server && you}
      </header>

      {parts}
    </Page>
  )
}

const Part = ({
  title,
  wide = false,
  children,
}: {
  title: string
  /** In the new look, over both columns. */
  wide?: boolean
  children: ReactNode
}) => (
  <section
    className={cn(either('mt-12', ''), wide && either('', 'col-span-full'))}
    data-place={`start#${title}`}
  >
    <h2 className="m-0 mb-3 text-section">{title}</h2>
    {children}
  </section>
)

function AppRow({
  app,
  home,
  above,
  has,
  onTold,
}: {
  app: HomeApp
  home: OwnHome
  /** Said once over all of them. */
  above: string | null
  has: Has
  onTold: (h: OwnHome) => void
}) {
  const { run, busy, error } = useAction()
  const [said, setSaid] = useState<Said>({})
  const { is, questions } = app
  // A disk that is away is said with its files.
  const waiting = is === 'coming' && app.libraries.some((l) => l.away)
  const problem = app.problem === above || waiting ? null : app.problem
  const open = home.stops === null && (is === 'stuck' || problem === null)
  const asks = open ? asksWith(is, questions) : []
  /** Where its files go is asked once somebody wants it. */
  const [asking, setAsking] = useState(false)
  const [disk, setDisk] = useState<Picked | undefined>(undefined)
  const where = {
    brings: open && (is === 'off' || is === 'stuck') ? app.brings : [],
    disks: home.disks,
    libraries: app.libraries,
    picked: disk === undefined ? pickedOf(home.disks, app.disks) : disk,
  }
  const disks = disksSent(where.brings, where.disks, where.libraries, where.picked)
  const add = () =>
    run(() => addHomeAppFn({ data: { id: app.id, answers: answersOf(asks, said), ...disks } }), {
      invalidate: false,
      onDone: (h) => {
        setSaid({})
        setAsking(false)
        onTold(h)
      },
    })
  const picks = asksWhere(where.brings, where.disks, where.libraries)
  const whole = takes(app, questions, said)
  const away = (now: Said) => othersWait(app.othersStay, app.memory, questions, now)
  const address = opensAt(app.address, home.server, globalThis.location)
  const works = is === 'runs' || is === 'coming'
  // One try after another: what went wrong is said until the next one gets somewhere.
  const waits = is === 'coming' && home.doing !== null
  // Gold is one button of the page: with two apps to open, neither is it.
  const alone = home.apps.filter((a) => a.address !== null).length === 1
  return (
    <li
      className={either(
        'flex flex-wrap items-center gap-4 border-border border-t py-4 first:border-t-0',
        'flex min-h-[84px] flex-wrap items-center gap-5 border-line border-t py-2.5 max-rail:gap-4 max-rail:py-3.5',
      )}
      data-app={app.id}
      data-is={is}
    >
      <IconTile src={app.icon} size={either(44, 64)} className={either('self-start', '')} />
      <div className="min-w-0 flex-1">
        <h3 className="m-0 text-body font-semibold">{app.name}</h3>
        <p className="m-0 mt-0.5 text-pretty text-ui text-muted-foreground">{app.does}</p>
        {is === 'off' && app.memory > 0 && (
          <p className="m-0 mt-1 text-note text-muted-foreground tabular-nums">
            {whole.download > 0 && `${sizeOf(whole.download)} to download, `}up to{' '}
            {sizeOf(whole.memory)} of memory
          </p>
        )}
        {(is === 'stuck' || (is === 'off' && problem === null)) && away(said) && (
          <p className="m-0 mt-1 text-note">
            Your other apps are away for a minute or more while it is added.
          </p>
        )}
        {is === 'runs' && address === null && (
          <p className="m-0 mt-1 text-note">
            It runs. Open it from Daedalus on your phone, or on a computer you added.
          </p>
        )}
        {is === 'coming' && !waiting && (problem === null || waits) && (
          <p className="m-0 mt-1 text-note" role="status">
            {home.doing ?? (above === null ? 'Starting' : 'It waits')}
          </p>
        )}
        <ItsFiles libraries={app.libraries} />
        {app.says.map((s) => (
          <p key={s} className="m-0 mt-1 text-note text-muted-foreground">
            {s}.
          </p>
        ))}
        {problem !== null && !waits && (
          <p
            className={cn(
              ERROR_NOTE,
              'mt-2 wrap-anywhere',
              LOOK && is === 'off' && 'text-foreground',
            )}
          >
            {problem}
            {is === 'coming' && ' It is tried again by itself.'}
          </p>
        )}
        {error !== null && <p className={`${ERROR_NOTE} mt-2`}>{error}</p>}
        <AddressRow has={has} app={app.id} name={app.name} className="mt-2" />
      </div>
      {address !== null ? (
        <Button asChild variant={either('default', alone ? 'default' : 'outline')}>
          <a href={address} target="_blank" rel="noreferrer">
            Open
          </a>
        </Button>
      ) : works || is === 'stuck' ? (
        problem !== null &&
        !waits && (
          <Button variant="outline" disabled={busy} onClick={add}>
            Try now
          </Button>
        )
      ) : (
        <Button
          variant="outline"
          disabled={busy || problem !== null || home.stops !== null}
          aria-expanded={picks ? asking : undefined}
          onClick={picks ? () => setAsking(!asking) : add}
        >
          {picks && asking ? 'Not now' : busy ? 'One moment' : 'Get'}
        </Button>
      )}
      {((picks && (asking || is === 'stuck')) ||
        (LOOK ? asks.length > 0 || (works && questions.length > 0) : questions.length > 0)) && (
        <div
          className={either(
            '-mt-4 basis-full pl-15 max-rail:pl-0',
            '-mt-5 basis-full pb-1 pl-[84px] max-rail:-mt-4 max-rail:pl-0',
          )}
        >
          {(asking || is === 'stuck') && (
            <WhereFilesGo {...where} onPick={setDisk} disabled={busy} />
          )}
          <Questions all={asks} said={said} onSay={setSaid} disabled={busy} />
          {picks && asking && is === 'off' && (
            <Button className="mt-2 mb-3 max-rail:w-full" disabled={busy} onClick={add}>
              {busy ? 'One moment' : `Get ${app.name}`}
            </Button>
          )}
          {works && (
            <AnswerAnew
              all={questions}
              again={is === 'runs'}
              away={away}
              send={(answers) => addHomeAppFn({ data: { id: app.id, answers } }).then(onTold)}
            />
          )}
        </div>
      )}
    </li>
  )
}
