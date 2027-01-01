import { Boxes, Code, Package } from 'lucide-react'
import { cn } from '../../lib/cn'
import type { Pin } from '../../lib/updates'
import { either } from '../../look/on'
import { LookUpdates } from '../../look/server/updates'
import type { UpdatesData } from '../../modules/system/data/updates'
import { useEsc } from '../esc'
import { IconTile } from '../icon-tile'
import { PageState } from '../parts'
import { MadeOf } from '../server/made-of'
import { DaedalusUpdate, EngineVersions, engineSays } from './daedalus'
import { UpdateGroup, UpdateRow } from './list'
import { QueueBar } from './queue'
import { PinReader, ReaderHead } from './reader'
import { Running } from './running'
import { CheckNow, UpdatesLine } from './state'
import { useReady } from './use-ready'

// What can be updated: the list at the left, and at the right what is new in the one that is open.
//
// The ticked ones are the queue the controller keeps, so the phone and Claude see the same. They move
// as one change, and go back together when one of them does not come up.

const DAEDALUS = 'daedalus'

export const ReadyView = either(OldReady, LookUpdates)

function OldReady({ d }: { d: UpdatesData }) {
  const of = useReady(d)
  const { pins, ready, held, engine, elsewhere, queue, poll, running, asked, tags, together } = of
  const { picked, nameOf, item } = of
  useEsc(picked !== null, of.close)

  const first = ready[0]?.key ?? (engine ? DAEDALUS : (held[0]?.key ?? null))
  const at = picked ?? first
  const p = pins.find((x) => x.key === at)
  const row = (x: Pin) => (
    <UpdateRow
      key={x.key}
      name={x.name}
      says={x.to === 'a new build' ? `${x.from}, a new build` : `${x.from} to ${x.to}`}
      icon={x.icon}
      Fallback={x.row.kind === 'manual' ? Package : Boxes}
      on={at === x.key}
      careful={!x.held && x.careful}
      ticked={of.isTicked(x)}
      {...(x.held ? {} : { onTick: () => of.tick(x) })}
      tickable={!poll.running}
      refused={of.refusedOf(x.row.container)}
      onOpen={() => of.pick(picked === x.key ? null : x.key)}
    />
  )

  const none = ready.length === 0 && !engine && elsewhere.length === 0
  const open = picked !== null || running
  return (
    <>
      <PageState>
        <UpdatesLine d={d} />
        <CheckNow at={d.checkedAt} />
      </PageState>
      <MadeOf of="updates" />
      <div className="grid grid-cols-[288px_minmax(0,1fr)] gap-x-14 @max-[52rem]/page:grid-cols-1">
        <div className={cn('flex flex-col gap-6 self-start', open && '@max-[52rem]/page:hidden')}>
          {none && (
            <p className="m-0 text-body text-muted-foreground">
              Everything runs its newest version.
            </p>
          )}
          {!none && (
            <UpdateGroup>
              {ready.map(row)}
              {engine && (
                <UpdateRow
                  name="Daedalus"
                  says={engineSays[d.engine.verdict]}
                  icon="/icon.svg"
                  full
                  Fallback={Code}
                  on={at === DAEDALUS}
                  onOpen={() => of.pick(picked === DAEDALUS ? null : DAEDALUS)}
                />
              )}
              {elsewhere.map(({ name, page, icon }) => (
                <UpdateRow
                  key={name}
                  name={name}
                  says="On its own page"
                  icon={icon}
                  Fallback={Boxes}
                  {...(page === undefined ? {} : { to: page.to })}
                />
              ))}
            </UpdateGroup>
          )}
          {held.length > 0 && <UpdateGroup title="Held on purpose">{held.map(row)}</UpdateGroup>}
        </div>
        <div className={cn('min-w-0', !open && '@max-[52rem]/page:hidden')}>
          {running ? (
            <Running
              poll={poll}
              names={(asked ?? []).map((q) => nameOf(q.container))}
              fallback={poll.status.targets.map(nameOf)}
              onDone={() => of.pick(null)}
            />
          ) : at === DAEDALUS ? (
            <article className="flex flex-col gap-5">
              <ReaderHead
                onBack={of.close}
                icon={<IconTile src="/icon.svg" size={52} full />}
                name="Daedalus"
                versions={<EngineVersions e={d.engine} />}
              />
              <DaedalusUpdate e={d.engine} />
            </article>
          ) : (
            p !== undefined && (
              <PinReader
                key={p.key}
                p={p}
                chosen={tags[p.key] ?? null}
                onChoose={(t) => of.choose(p, t)}
                busy={poll.running}
                refusal={
                  asked?.some((q) => q.container === p.row.container) === true && !together
                    ? poll.refusal
                    : null
                }
                quiet={queue.length > 0}
                onUpdate={(toTag, typed) => of.run([{ ...item(p, toTag), typed }], false)}
                onBack={of.close}
              />
            )
          )}
        </div>
      </div>
      {!running && (
        <QueueBar
          queue={queue}
          nameOf={nameOf}
          busy={poll.running}
          onClear={of.clear}
          refusal={of.barRefusal}
          onRun={(q) => of.run(q, true)}
        />
      )}
    </>
  )
}
