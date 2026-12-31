import { useState } from 'react'
import { useEsc } from '../../components/esc'
import { PageAction, PageState } from '../../components/parts'
import { MadeOf } from '../../components/server/made-of'
import { Button } from '../../components/ui/button'
import { Find } from '../../components/ui/find'
import { DaedalusUpdate, EngineVersions, engineSays } from '../../components/updates/daedalus'
import { QueueBar } from '../../components/updates/queue'
import { notesKept, readNotes } from '../../components/updates/read-notes'
import { PinReader, ReaderHead } from '../../components/updates/reader'
import { Running } from '../../components/updates/running'
import { type Ready, useReady } from '../../components/updates/use-ready'
import { RELEASE } from '../../host/controller/generated/constants'
import { called } from '../../lib/called'
import { cn } from '../../lib/cn'
import { num } from '../../lib/format'
import { homeComputer } from '../../lib/home-computer'
import { findsPin, type Pin } from '../../lib/updates'
import type { UpdatesData } from '../../modules/system/data/updates'
import { Ask } from '../ask'
import { AppPicture } from '../dots'
import { idOf, pictureOf } from '../mark'
import { ALL, Part } from '../part'
import { RowButton, RowLink, RowTick, UpdateLine, UpdateLines } from './updates-list'
import { breaksIn, newsOf, useNewsOf } from './updates-notes'
import { UpdatesFoot } from './updates-when'

// Everything that can be updated, one row each with its button. A name opens what is new in it, in
// the place of the list. Several can be chosen: the controller keeps them, as the phone sees them.

const ENGINE = 'daedalus'
const NUMBER = ['None', 'One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine']
const count = (n: number) => NUMBER[n] ?? num(n)

const faceOf = (p: Pin) => (
  <AppPicture
    id={p.icon === null ? pictureOf(p.row.container) : pictureOf(idOf(p.icon))}
    name={p.name}
  />
)

export function LookUpdates({ d }: { d: UpdatesData }) {
  const of = useReady(d)
  const { ready, picked, running, poll, asked } = of
  useEsc(picked !== null, of.close)
  const { settled } = useNewsOf(ready)
  const reading = ready.filter((p) => newsOf(p, settled).read).length
  const total = ready.length + (of.engine ? 1 : 0) + of.elsewhere.length
  return (
    <>
      {!running && (
        <PageState>
          {d.probeMissing || d.checkedAt === null
            ? 'What is new could not be read now.'
            : total === 0
              ? 'Everything is on its newest version.'
              : `${num(total)} ${total === 1 ? 'is' : 'are'} ready.${
                  reading === 0
                    ? ''
                    : total === 1
                      ? ' It needs you to read something first.'
                      : ` ${count(reading)} ${reading === 1 ? 'needs' : 'need'} you to read something first.`
                }`}
        </PageState>
      )}
      <MadeOf of="updates" />
      {running ? (
        <Running
          poll={poll}
          names={(asked ?? []).map((q) => of.nameOf(q.container))}
          fallback={poll.status.targets.map(of.nameOf)}
          onDone={() => of.pick(null)}
        />
      ) : picked === null ? (
        <List d={d} of={of} settled={settled} total={total} />
      ) : (
        <Reader d={d} of={of} at={picked} />
      )}
    </>
  )
}

function List({
  d,
  of,
  settled,
  total,
}: {
  d: UpdatesData
  of: Ready
  settled: ReadonlySet<string>
  total: number
}) {
  const { ready, held, poll, queue } = of
  const [q, setQ] = useState('')
  const [choosing, setChoosing] = useState(false)
  const several = choosing || queue.length > 0
  // The one whose notes are looked at before it starts.
  const [looks, setLooks] = useState<string | null>(null)
  const [asks, setAsks] = useState<Pin[] | null>(null)
  const others = ready.filter((p) => !newsOf(p, settled).read)
  const news = (p: Pin) => newsOf(p, settled)
  const word = q.trim().toLowerCase()
  const has = (name: string) => word === '' || name.toLowerCase().includes(word)
  const found = ready.filter((p) => word === '' || findsPin(p, word))
  const here = homeComputer()

  /** Those of `pins` with nothing to read first; the notes that are still coming are waited for. */
  const calm = async (pins: readonly Pin[]): Promise<Pin[]> => {
    const all = await Promise.all(
      pins.map(async (p) => {
        const id = p.row.container
        const notes =
          notesKept(id) ?? (p.row.hasNotes ? await readNotes(id).catch(() => undefined) : undefined)
        return breaksIn(p, notes).length === 0
      }),
    )
    return pins.filter((_, i) => all[i])
  }
  const start = async (p: Pin) => {
    setLooks(p.key)
    const [fine] = await calm([p])
    setLooks(null)
    if (fine === undefined) of.pick(p.key)
    else of.run([of.item(p)], false)
  }
  const startAll = async () => {
    setLooks(ALL_OF)
    const fine = await calm(others)
    setLooks(null)
    if (fine.length > 0) setAsks(fine)
  }

  const actOf = (p: Pin) =>
    several ? (
      <RowTick on={of.isTicked(p)} of={p.name} busy={poll.running} onPress={() => of.tick(p)} />
    ) : news(p).read ? (
      <RowButton says="Read" of={p.name} onPress={() => of.pick(p.key)} />
    ) : (
      <RowButton
        says={looks === p.key ? 'Looking' : 'Update'}
        of={p.name}
        busy={looks !== null || poll.running}
        onPress={() => void start(p)}
      />
    )
  const refusedOf = (p: Pin) =>
    of.refusedOf(p.row.container) ??
    (!of.together && of.asked?.some((x) => x.container === p.row.container) === true
      ? poll.refusal
      : null)
  const empty =
    found.length === 0 &&
    !(of.engine && has(called(ENGINE))) &&
    !of.elsewhere.some((e) => has(e.name))
  return (
    <>
      <PageAction>
        <span className="flex items-center gap-2.5 max-rail:w-full">
          {total > 5 && <Find label="Find an update" value={q} onChange={setQ} />}
          {!several && others.length > 1 && (
            <Button
              type="button"
              className="max-rail:px-3"
              disabled={looks !== null || poll.running}
              onClick={() => void startAll()}
            >
              {others.length === total
                ? `Update all ${num(total)}`
                : `Update the other ${num(others.length)}`}
            </Button>
          )}
        </span>
      </PageAction>
      {total > 0 && (
        <UpdateLines top label="Ready to update">
          {found.map((p) => (
            <UpdateLine
              key={p.key}
              face={faceOf(p)}
              name={p.name}
              news={news(p)}
              from={p.from}
              to={p.to}
              on={here}
              onOpen={() => of.pick(p.key)}
              refused={refusedOf(p)}
            >
              {actOf(p)}
            </UpdateLine>
          ))}
          {of.engine && has(called(ENGINE)) && (
            <UpdateLine
              face={<AppPicture id={ENGINE} name={called(ENGINE)} />}
              name={called(ENGINE)}
              news={{ read: false, says: `${engineSays[d.engine.verdict]}.` }}
              {...engineMoves(d)}
              on={here}
              onOpen={() => of.pick(ENGINE)}
            >
              <RowButton says="Read" of={called(ENGINE)} onPress={() => of.pick(ENGINE)} />
            </UpdateLine>
          )}
          {of.elsewhere
            .filter((e) => has(e.name))
            .map(({ name, page, icon }) => (
              <UpdateLine
                key={name}
                face={<AppPicture id={icon === null ? '' : pictureOf(idOf(icon))} name={name} />}
                name={name}
                news={{ read: false, says: 'Is updated on its own page.' }}
              >
                {page !== undefined && <RowLink page={page} of={name} />}
              </UpdateLine>
            ))}
          {empty && (
            <li className="py-5 text-muted-foreground text-ui">Nothing here is called that.</li>
          )}
        </UpdateLines>
      )}
      {ready.length > 1 && queue.length === 0 && (
        <button type="button" className={cn(ALL, 'mt-4')} onClick={() => setChoosing(!choosing)}>
          {choosing ? 'Choose none' : 'Choose several'}
        </button>
      )}
      {held.length > 0 && word === '' && (
        <Part
          title="Held on purpose"
          place="system/updates#Held on purpose"
          className={total > 0 ? 'mt-10' : ''}
        >
          <UpdateLines label="Held on purpose">
            {held.map((p) => (
              <UpdateLine
                key={p.key}
                face={faceOf(p)}
                name={p.name}
                news={{ read: false, says: 'Is moved by hand, not with a button.' }}
                from={p.from}
                to={p.to}
                on={here}
                onOpen={() => of.pick(p.key)}
              >
                <RowButton says="Read" of={p.name} onPress={() => of.pick(p.key)} />
              </UpdateLine>
            ))}
          </UpdateLines>
        </Part>
      )}
      <UpdatesFoot checkedAt={d.checkedAt} />
      <QueueBar
        queue={queue}
        nameOf={of.nameOf}
        busy={poll.running}
        onClear={() => {
          setChoosing(false)
          of.clear()
        }}
        refusal={of.barRefusal}
        onRun={(x) => of.run(x, true)}
      />
      <Ask
        open={asks !== null}
        title={`Update ${num(asks?.length ?? 0)} apps?`}
        act="Update"
        mild
        onClose={() => setAsks(null)}
        onAct={() => {
          const pins = asks ?? []
          setAsks(null)
          of.run(
            pins.map((p) => of.item(p)),
            true,
          )
        }}
      >
        <p className="m-0">
          <span className="text-foreground">{(asks ?? []).map((p) => p.name).join(', ')}.</span>{' '}
          Each is away for a moment. If one does not come up well, all go back to the version they
          have now.
        </p>
      </Ask>
    </>
  )
}
const ALL_OF = '*'

const engineMoves = ({ engine: e }: UpdatesData): { from?: string; to?: string } =>
  e.release === null ? {} : { from: RELEASE, to: e.release.release ?? e.release.build }

function Reader({ d, of, at }: { d: UpdatesData; of: Ready; at: string }) {
  const p = of.pins.find((x) => x.key === at)
  if (at === ENGINE)
    return (
      <article className="flex max-w-[46rem] flex-col gap-5">
        <ReaderHead
          onBack={of.close}
          icon={<AppPicture id={ENGINE} name={called(ENGINE)} size={2} />}
          name={called(ENGINE)}
          versions={<EngineVersions e={d.engine} />}
        />
        <DaedalusUpdate e={d.engine} />
      </article>
    )
  if (p === undefined) return null
  return (
    <div className="max-w-[46rem]">
      <PinReader
        key={p.key}
        p={p}
        chosen={of.tags[p.key] ?? null}
        onChoose={(t) => of.choose(p, t)}
        busy={of.poll.running}
        refusal={
          of.asked?.some((q) => q.container === p.row.container) === true && !of.together
            ? of.poll.refusal
            : null
        }
        quiet={of.queue.length > 0}
        onUpdate={(toTag, typed) => of.run([{ ...of.item(p, toTag), typed }], false)}
        onBack={of.close}
      />
    </div>
  )
}
