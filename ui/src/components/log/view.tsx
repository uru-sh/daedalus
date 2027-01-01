import { ListFilter } from 'lucide-react'
import { type ReactNode, useEffect, useRef, useState } from 'react'
import { compact, num } from '../../lib/format'
import { canReadLogs, whyNoLogs } from '../../lib/log-counts'
import { LEVEL_PICKS } from '../../lib/log-lines'
import { LOG_RANGES, type Stream } from '../../lib/log-source'
import { LookLog, type Tally } from '../../look/log/view'
import { either, LOOK } from '../../look/on'
import { Segmented } from '../controls'
import { Find } from '../cut'
import { HAS_SESSION, InBrowser } from '../in-browser'
import { SidePanel } from '../parts'
import { Button } from '../ui/button'
import { Chosen, Key, Nothing, Waiting } from './bits'
import { Facets } from './facets'
import { LinePanel, RepeatPanel } from './line-panel'
import { Listed } from './lines'
import { type Look, type Reading, useReader } from './reader'
import { clockAt } from './times'
import { Volume } from './volume'
import { useWho } from './who'

export type { Look }

const NOTICE = either(
  'm-0 rounded-2xl bg-raised px-4.5 py-3.5 text-muted-foreground text-ui',
  'm-0 text-muted-foreground text-ui',
)
export type LogViewProps = Reading & {
  /** To one of the logs in it; absent where the page is about this one. */
  onSource?: (source: Stream) => void
  /** Before the search field. */
  pick?: ReactNode
  /** After the ranges. */
  tools?: ReactNode
  /** The count of lines and errors, for the head of the page. */
  onSay?: (said: string) => void
  /** The same as figures, for the new look. */
  onTally?: (tally: Tally) => void
}

/** The log of the whole home or of one thing: how much over the time, and the lines themselves. */
export function LogView(props: LogViewProps) {
  if (!HAS_SESSION)
    return (
      <InBrowser path={window.location.pathname + window.location.search}>
        Logs open in the browser.
      </InBrowser>
    )
  if (!canReadLogs()) return <p className={NOTICE}>{whyNoLogs()}</p>
  return LOOK ? <LookLog {...props} /> : <Reader {...props} />
}

function Reader({
  source,
  look,
  onLook,
  live,
  onLive,
  onSource,
  pick,
  tools,
  onSay,
}: LogViewProps) {
  const who = useWho()
  const [choose, setChoose] = useState(false)
  const {
    text,
    setText,
    picks,
    setPicks,
    view,
    setView,
    open,
    setOpen,
    read,
    counts,
    near,
    known,
    lines,
    rows,
    shown,
    runs,
    kinds,
    total,
    errors,
    bars,
    marks,
    step,
    narrowed,
    clear,
    go,
    row,
    kind,
    longer,
  } = useReader({ source, look, onLook, live, onLive })
  const { before, older } = read
  const said =
    total === null
      ? null
      : `${compact(total)} ${total === 1 ? 'line' : 'lines'}${look.levels.length > 0 ? '' : errors === 0 ? ', no errors' : `, ${compact(errors)} ${errors === 1 ? 'error' : 'errors'}`}`
  const say = useRef(onSay)
  say.current = onSay
  useEffect(
    () => say.current?.(said ?? (near === 'failed' ? 'Newest lines' : 'Counting')),
    [said, near],
  )

  const facets = (
    <Facets
      counts={known}
      rows={rows}
      levels={look.levels}
      onLevels={(levels) => onLook({ levels })}
      source={source}
      {...(onSource === undefined ? {} : { onSource })}
      picks={picks}
      onPicks={setPicks}
    />
  )
  if (read.state === 'unlisted')
    return <p className={NOTICE}>The lines of this one are private and not shown here.</p>
  return (
    <div className="@container/log flex min-w-0 flex-col gap-6">
      <div className="flex flex-wrap items-center gap-2">
        {pick}
        <Find
          value={text}
          onChange={setText}
          label="Search the lines"
          className="w-auto min-w-44 flex-1 max-rail:w-auto"
        />
        <Button
          variant="outline"
          size="icon"
          aria-label="Filters"
          title="Filters"
          className="@min-[58rem]/log:hidden"
          onClick={() => setChoose(true)}
        >
          <ListFilter />
        </Button>
        <Segmented
          label="How far back"
          value={look.range}
          onChange={(range) => onLook({ range, between: null })}
          options={[...LOG_RANGES]}
          className="max-rail:w-full max-rail:flex-nowrap max-rail:[&>button]:flex-1 max-rail:[&>button]:px-1.5"
        />
        {tools}
      </div>
      {counts === null ? (
        <div aria-hidden="true" className="h-[7.25rem]" />
      ) : counts === 'failed' ? (
        <p className="m-0 text-muted-foreground text-ui">
          There is too much to count in this time. The newest lines are below; a shorter time or one
          log counts.
        </p>
      ) : (
        <Volume
          bars={bars}
          marks={marks}
          picked={look.between === null ? null : [look.between[0], look.between[1]]}
          onPick={(between) => {
            if (between !== null) onLive(false)
            onLook({ between })
          }}
        />
      )}
      <div className="grid grid-cols-[minmax(0,1fr)] gap-10 @min-[58rem]/log:grid-cols-[184px_minmax(0,1fr)]">
        <div className="@max-[58rem]/log:hidden">{facets}</div>
        <div className="min-w-0">
          <div className="mb-3 flex min-h-8 flex-wrap items-center gap-2">
            <Segmented
              label="Shown as"
              value={view}
              onChange={(v) => {
                setView(v)
                setOpen(null)
              }}
              options={[
                { value: 'lines', label: 'Lines' },
                { value: 'repeats', label: 'Repeats' },
              ]}
            />
            {look.between !== null && (
              <Chosen onDrop={() => onLook({ between: null })}>
                {`${clockAt(look.between[0])} to ${clockAt(look.between[1])}`}
              </Chosen>
            )}
            {look.levels.map((l) => (
              <Chosen key={l} onDrop={() => onLook({ levels: look.levels.filter((x) => x !== l) })}>
                {LEVEL_PICKS.find((x) => x.id === l)?.label}
              </Chosen>
            ))}
            {picks.map((p) => (
              <Chosen
                key={`${p.key} ${p.value} ${String(p.not)}`}
                onDrop={() => setPicks(picks.filter((x) => x !== p))}
              >
                {`${p.not ? 'Not ' : ''}${p.key === 'answer' || p.key === 'asked' ? '' : `${p.key} `}${p.value}`}
              </Chosen>
            ))}
            {picks.length + look.levels.length + (look.between === null ? 0 : 1) > 1 && (
              <Button variant="ghost" size="sm" onClick={clear}>
                Clear
              </Button>
            )}
            <span className="ml-auto text-muted-foreground text-note max-rail:hidden">
              {live ? (
                'New lines arrive on top'
              ) : (
                <>
                  <Key>J</Key> <Key>K</Key> move, <Key>L</Key> live
                </>
              )}
            </span>
          </div>
          {read.gap && (
            <p className="m-0 mb-2 text-muted-foreground text-note">
              Lines came faster than they could be shown: some are missing here.
            </p>
          )}
          {read.state === 'failed' ? (
            <p className="m-0 flex flex-wrap items-center gap-3 py-6 text-muted-foreground text-ui">
              The lines could not be read now.
              <Button variant="outline" size="sm" onClick={read.again}>
                Try again
              </Button>
            </p>
          ) : read.state === 'reading' && lines.length === 0 ? (
            <Waiting />
          ) : shown.length === 0 ? (
            <Nothing
              narrowed={narrowed}
              onClear={clear}
              longer={longer?.label}
              onLonger={() => longer !== undefined && onLook({ range: longer.value })}
            />
          ) : (
            <Listed
              runs={view === 'lines' ? runs : null}
              kinds={kinds}
              source={source}
              find={look.find}
              open={open}
              onOpen={(one) => setOpen((was) => (was === one ? null : one))}
              busy={read.state === 'reading'}
            />
          )}
          {lines.length > 0 && read.state !== 'failed' && (
            <p className="m-0 mt-3 flex items-center gap-3.5 text-muted-foreground text-note tabular-nums">
              {`${view === 'repeats' ? 'In the newest ' : ''}${num(picks.length > 0 ? shown.length : lines.length)}${total !== null && total > lines.length ? ` of ${compact(total)}` : ''} lines`}
              {before !== 'none' && (
                <Button variant="ghost" size="sm" disabled={before === 'reading'} onClick={older}>
                  Show older
                </Button>
              )}
            </p>
          )}
        </div>
      </div>
      {choose && (
        <SidePanel
          title="Filters"
          onClose={() => setChoose(false)}
          actions={<Button onClick={() => setChoose(false)}>Show the lines</Button>}
        >
          {facets}
        </SidePanel>
      )}
      {row !== undefined && (
        <LinePanel
          row={row}
          source={row.source ?? source}
          who={who(row.source ?? source)}
          alike={kinds.find((k) => k.like === row.like)?.times ?? 1}
          onClose={() => setOpen(null)}
          onStep={step}
          onRepeat={() => {
            setView('repeats')
            setOpen(row.like)
          }}
          {...go}
        />
      )}
      {kind !== undefined && (
        <RepeatPanel
          r={kind}
          who={who(kind.row.source ?? source)}
          onClose={() => setOpen(null)}
          onStep={step}
          onFind={go.onFind}
        />
      )}
    </div>
  )
}
