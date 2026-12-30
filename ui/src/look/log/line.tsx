import { Link } from '@tanstack/react-router'
import { ChevronDownIcon, ChevronUpIcon } from 'lucide-react'
import { type ReactNode, useEffect, useState } from 'react'
import { useEsc } from '../../components/esc'
import { findable, type Narrow, OWN, useAround, useCopied } from '../../components/log/line-panel'
import { RecordText } from '../../components/log/record'
import { clockAt, momentAt, secondAt } from '../../components/log/times'
import type { LogOwner } from '../../components/log/who'
import { SidePanel } from '../../components/parts'
import { useModules } from '../../components/tab-status'
import { Button } from '../../components/ui/button'
import { cn } from '../../lib/cn'
import { num } from '../../lib/format'
import { ownerTo } from '../../lib/home'
import { fieldsOf, LEVELS } from '../../lib/log-format'
import { partOf, pickOf, type Repeat, sayOf, secondsOf, type Told } from '../../lib/log-lines'
import type { LogSource } from '../../lib/log-source'
import { ALL, LINES } from '../part'
import { badOf } from './lines'

// One line, or one kind of line, beside the others: what it says, its parts, and the ones like it.

type Frame = { wide: boolean; onClose: () => void; onStep: (by: 1 | -1) => void }

/** Beside the lines where there is room for it, else over them. J and K walk, Esc closes. */
function Beside({
  title,
  wide,
  onClose,
  onStep,
  children,
}: Frame & { title: string; children: ReactNode }) {
  useEsc(wide, onClose)
  useEffect(() => {
    if (!wide) return
    const key = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || (e.key !== 'j' && e.key !== 'k')) return
      if (
        e.target instanceof Element &&
        e.target.closest('input,textarea,select,[role=dialog],[role=listbox]') !== null
      )
        return
      e.preventDefault()
      onStep(e.key === 'j' ? 1 : -1)
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [wide, onStep])
  if (!wide)
    return (
      <SidePanel title={title} onClose={onClose} onStep={onStep}>
        <div>{children}</div>
      </SidePanel>
    )
  return (
    <aside
      aria-label={title}
      className="sticky top-5 max-h-[calc(100dvh-40px)] min-w-0 self-start overflow-y-auto border-line border-l pb-4 pl-8 @max-[60rem]/log:pl-6 max-rail:hidden"
    >
      <div className="flex items-center gap-1">
        <h2 className="m-0 mr-auto text-section">{title}</h2>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="The one before"
          title="The one before, K"
          onClick={() => onStep(-1)}
        >
          <ChevronUpIcon />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="The next one"
          title="The next one, J"
          onClick={() => onStep(1)}
        >
          <ChevronDownIcon />
        </Button>
        <button type="button" className={cn(ALL, 'ml-1.5')} onClick={onClose}>
          Close
        </button>
      </div>
      {children}
    </aside>
  )
}

const Said = ({ r }: { r: Told }) => (
  <p className="m-0 mt-2.5 mb-4 max-h-60 overflow-y-auto whitespace-pre-wrap font-mono text-[12.5px] leading-[18px] [overflow-wrap:anywhere]">
    {r.say}
    {r.shortened && ' … (shortened)'}
  </p>
)
const Copy = ({ text }: { text: string }) => {
  const [done, copy] = useCopied(text)
  return (
    <Button variant="outline" size="sm" onClick={copy}>
      {done ? 'Copied' : 'Copy'}
    </Button>
  )
}
const Head = ({ title, children }: { title: string; children?: ReactNode }) => (
  <div className="mt-6 flex items-baseline justify-between gap-3">
    <h3 className="m-0 text-section">{title}</h3>
    {children !== undefined && <span className="flex flex-none gap-4">{children}</span>}
  </div>
)
const Plain = ({ k, children, bad = false }: { k: string; children: ReactNode; bad?: boolean }) => (
  <li className="flex min-h-10 items-center justify-between gap-x-4 py-1.5 text-ui">
    <span className="min-w-0 flex-none text-muted-foreground">{k}</span>
    <span
      className={cn('min-w-0 text-right [overflow-wrap:anywhere]', bad && 'font-medium text-bad')}
    >
      {children}
    </span>
  </li>
)
const Whole = ({ raw }: { raw: string }) => (
  <details className="mt-6 border-line border-t pt-3">
    <summary className="cursor-pointer text-muted-foreground text-note hover:text-foreground">
      The whole line as it was written
    </summary>
    <RecordText raw={raw} />
  </details>
)

/** A part of the line. A press offers what can be done with it. */
function Part({
  k,
  v,
  bad = false,
  onOnly,
  onHide,
}: {
  k: string
  v: string
  bad?: boolean
  onOnly?: (() => void) | undefined
  onHide?: (() => void) | undefined
}) {
  const [open, setOpen] = useState(false)
  return (
    <li>
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex min-h-10 w-full cursor-pointer items-center justify-between gap-x-4 border-0 bg-transparent p-0 py-1.5 text-left text-foreground text-ui decoration-2 decoration-gold underline-offset-4 hover:[&>:last-child]:underline max-rail:min-h-11"
      >
        <span className="max-w-[45%] flex-none text-muted-foreground [overflow-wrap:anywhere]">
          {k}
        </span>
        <span
          className={cn(
            'min-w-0 text-right [overflow-wrap:anywhere]',
            open ? 'line-clamp-none' : 'line-clamp-2',
            bad && 'font-medium text-bad',
          )}
        >
          {v === '' ? 'Empty' : v}
        </span>
      </button>
      {open && (
        <span className="flex flex-wrap justify-end gap-2 pt-1 pb-3">
          {onOnly !== undefined && (
            <Button variant="outline" size="sm" onClick={onOnly}>
              Only these
            </Button>
          )}
          {onHide !== undefined && (
            <Button variant="outline" size="sm" onClick={onHide}>
              Hide these
            </Button>
          )}
          <Copy text={v} />
        </span>
      )}
    </li>
  )
}

export function LookLinePanel({
  row,
  source,
  who,
  like,
  onRepeat,
  wide,
  onClose,
  onStep,
  ...go
}: Narrow &
  Frame & {
    row: Told
    /** The log it is from. */
    source: LogSource
    who: LogOwner
    /** The ones like it that are here. */
    like: Repeat | undefined
    onRepeat: () => void
  }) {
  const to = ownerTo(who.owner, useModules())
  const at = secondsOf(row.atNs)
  const level = pickOf(row.level)
  const near = useAround(row, source)
  const pick = (key: string, value: string, not: boolean) => () =>
    go.onPicks([...go.picks, { key, value, not }])
  const a = row.fields.length > 0 ? null : row.asked
  const answer = `${String(row.asked?.status ?? '')[0] ?? ''}xx`
  const alike = like?.times ?? 1
  return (
    <Beside title="This line" wide={wide} onClose={onClose} onStep={onStep}>
      <Said r={row} />
      <div className="flex flex-wrap gap-2.5">
        <Copy text={row.line} />
        <Button
          variant="outline"
          size="sm"
          onClick={() => go.onAround([Math.floor(at) - 60, Math.ceil(at) + 60])}
        >
          Lines around it
        </Button>
        {row.source !== undefined && to !== null && (
          <Button asChild variant="outline" size="sm">
            <Link {...to}>{`Page of ${who.owner?.name ?? who.name}`}</Link>
          </Button>
        )}
      </div>
      <Head title="Its parts" />
      <ul className={LINES}>
        <Part k="Time" v={momentAt(at)} />
        <Part
          k="Level"
          v={LEVELS[row.level].label}
          bad={badOf(row)}
          onOnly={level === null ? undefined : () => go.onLevels([level])}
        />
        <Part k="From" v={who.name} />
        {a !== null && (
          <>
            <Part
              k="Asked with"
              v={a.method}
              onOnly={pick('asked', a.method, false)}
              onHide={pick('asked', a.method, true)}
            />
            {a.path !== null && <Part k="Path" v={a.path} />}
            {a.status !== null && (
              <Part
                k="Answer"
                v={String(a.status)}
                onOnly={pick('answer', answer, false)}
                onHide={pick('answer', answer, true)}
              />
            )}
            {a.took !== null && <Part k="Took" v={a.took} />}
          </>
        )}
        {row.fields.map(([k, v], i) => (
          <Part
            // biome-ignore lint/suspicious/noArrayIndexKey: a line can hold the same part twice.
            key={`${k} ${String(i)}`}
            k={k}
            v={v}
            onOnly={OWN.test(k) ? undefined : pick(k, v, false)}
            onHide={OWN.test(k) ? undefined : pick(k, v, true)}
          />
        ))}
      </ul>
      <p className="m-0 mt-2.5 text-muted-foreground text-note">
        Press a part to see only those lines, or to hide them.
      </p>
      <Head title="The same line">
        {alike > 1 && (
          <button type="button" className={ALL} onClick={onRepeat}>
            Show them
          </button>
        )}
        {partOf(row.say).length > 3 && (
          <button type="button" className={ALL} onClick={() => go.onFind(findable(row))}>
            Find all
          </button>
        )}
      </Head>
      <ul className={LINES}>
        <Plain k="In the lines here">{alike > 1 ? `${num(alike)} times` : 'Only this one'}</Plain>
        {like !== undefined && alike > 1 && <Plain k="First time">{clockAt(like.first)}</Plain>}
      </ul>
      {near !== null && near !== 'reading' && (
        <>
          <Head title="Around it" />
          <ol className="m-0 mt-2.5 list-none p-0 font-mono text-axis leading-[18px]">
            {near.map((l) => (
              <li
                key={l.id}
                className={cn(
                  '-mx-1.5 flex gap-2.5 rounded px-1.5 py-0.5 text-muted-foreground',
                  l.atNs === row.atNs && 'bg-pick text-foreground',
                )}
              >
                <time className="flex-none">{secondAt(secondsOf(l.atNs))}</time>
                <span className="min-w-0 truncate">
                  {sayOf({ line: l.line, fields: fieldsOf(l.line) })}
                </span>
              </li>
            ))}
          </ol>
        </>
      )}
      <Whole raw={row.line} />
    </Beside>
  )
}

/** A kind of line: how often in what is here, first and last. */
export function LookRepeatPanel({
  r,
  who,
  onFind,
  ...frame
}: Frame & { r: Repeat; who: LogOwner; onFind: (find: string) => void }) {
  return (
    <Beside title="This kind of line" {...frame}>
      <Said r={r.row} />
      <div className="flex flex-wrap gap-2.5">
        <Button variant="outline" size="sm" onClick={() => onFind(findable(r.row))}>
          Show each one
        </Button>
        <Copy text={r.row.line} />
      </div>
      <ul className={cn(LINES, 'mt-6')}>
        <Plain k="In the lines here">{`${num(r.times)} times`}</Plain>
        <Plain k="Level" bad={badOf(r.row)}>
          {LEVELS[r.row.level].label}
        </Plain>
        <Plain k="From">{who.name}</Plain>
        <Plain k="First time">{clockAt(r.first)}</Plain>
        <Plain k="Last time">{clockAt(r.last)}</Plain>
      </ul>
      <Whole raw={r.row.line} />
    </Beside>
  )
}
