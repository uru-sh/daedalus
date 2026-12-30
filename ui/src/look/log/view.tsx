import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { Segmented } from '../../components/controls'
import { LogMenu } from '../../components/log/menu'
import { type Look, type Reading, useReader } from '../../components/log/reader'
import { clockAt } from '../../components/log/times'
import { useWho } from '../../components/log/who'
import { SidePanel } from '../../components/parts'
import { Button } from '../../components/ui/button'
import { Input } from '../../components/ui/input'
import { Picker } from '../../components/ui/picker'
import { Switch } from '../../components/ui/switch'
import { cn } from '../../lib/cn'
import { num } from '../../lib/format'
import { LEVEL_PICKS, type Pick1 } from '../../lib/log-lines'
import { LOG_RANGES, type LogRange, type Stream } from '../../lib/log-source'
import { Icon } from '../dots'
import { ALL, Open, Unread } from '../part'
import { ANSWERS, LookFacets } from './facets'
import { LookLinePanel, LookRepeatPanel } from './line'
import { LookLines } from './lines'
import { LookVolume } from './volume'

// The log in the new look: what is looked for on one line, how much over the time, what to choose
// from at the left, the lines, and the open one beside them.

/** How many lines, for the head of a page; null while they are counted or where that is too much. */
export type Tally = { total: number | null; errors: number | null }

export type LookLogProps = Reading & {
  onSource?: ((source: Stream) => void) | undefined
  /** Whose log, before the search field. */
  pick?: ReactNode
  onTally?: ((tally: Tally) => void) | undefined
}

/** Whether there is room beside the lines for an open one. */
function useWide() {
  const box = useRef<HTMLDivElement>(null)
  const [wide, set] = useState(true)
  useLayoutEffect(() => {
    if (box.current === null) return
    const size = new ResizeObserver(([e]) => e !== undefined && set(e.contentRect.width >= 640))
    size.observe(box.current)
    return () => size.disconnect()
  }, [])
  return { box, wide }
}

const nameOf = (key: string): string =>
  key === 'answer' ? 'Answers' : key === 'asked' ? 'Asked with' : key
const partSays = (p: Pick1): string =>
  p.key === 'answer' ? (ANSWERS[p.value] ?? p.value) : p.value

export function LookLog({ onSource, pick, onTally, ...reading }: LookLogProps) {
  const { source, look, onLook, live, onLive } = reading
  const r = useReader(reading)
  const who = useWho()
  const { box, wide } = useWide()
  const [choose, setChoose] = useState(false)
  const { total, errors, read, picks } = r

  const tell = useRef(onTally)
  tell.current = onTally
  useEffect(() => tell.current?.({ total, errors }), [total, errors])

  if (read.state === 'unlisted')
    return (
      <p className="m-0 text-muted-foreground text-ui">
        The lines of this one are private and not shown here.
      </p>
    )
  const facets = (
    <LookFacets
      counts={r.known}
      rows={r.rows}
      levels={look.levels}
      onLevels={(levels) => onLook({ levels })}
      source={source}
      onSource={onSource}
      picks={picks}
      onPicks={r.setPicks}
    />
  )
  const chips = chipsOf(look, picks, onLook, r.setPicks)
  const range = (value: LogRange) => onLook({ range: value, between: null })
  const open = r.row !== undefined || r.kind !== undefined
  const listed = picks.length > 0 ? r.shown.length : r.lines.length
  const shown =
    total !== null && total > r.lines.length
      ? `${num(listed)} of ${num(total)}`
      : `${num(listed)} ${listed === 1 ? 'line' : 'lines'}`
  const frame = { wide, onClose: () => r.setOpen(null), onStep: r.step }
  const liveSwitch = (
    // biome-ignore lint/a11y/noLabelWithoutControl: the switch in it is its control.
    <label className="flex cursor-pointer items-center gap-2.5 text-ui">
      Live
      <Switch checked={live} onCheckedChange={onLive} aria-label="Live: new lines arrive on top" />
    </label>
  )
  return (
    <div ref={box} className="@container/log min-w-0">
      <div className="mb-5 flex flex-wrap items-center gap-2.5">
        <span className="contents max-rail:order-2">{pick}</span>
        <span className="relative w-[300px] min-w-0 @max-[60rem]/log:w-auto @max-[60rem]/log:flex-1 max-rail:order-first max-rail:!basis-full">
          <Icon
            name="search"
            className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-muted-foreground"
          />
          <Input
            type="search"
            aria-label="Find words in the lines"
            placeholder="Find words in the lines"
            value={r.text}
            onChange={(e) => r.setText(e.target.value)}
            className="h-9 pl-10 max-rail:h-11"
          />
        </span>
        <Button
          variant="outline"
          className="@min-[60rem]/log:hidden max-rail:order-3"
          onClick={() => setChoose(true)}
        >
          Filters
          {chips.length > 0 && <span className="text-muted-foreground">{chips.length}</span>}
        </Button>
        <Segmented
          label="How far back"
          value={look.range}
          onChange={range}
          options={[...LOG_RANGES]}
          className="@max-[60rem]/log:hidden"
        />
        <span className="@min-[60rem]/log:hidden max-rail:order-4 max-rail:ml-auto">
          <Picker
            aria-label="How far back"
            look="chip"
            value={look.range}
            onChange={(v) => range(v as LogRange)}
            options={[...LOG_RANGES]}
          />
        </span>
        <span className="ml-auto flex items-center gap-3.5 max-rail:hidden">
          {liveSwitch}
          <LogMenu source={source} look={look} />
        </span>
      </div>
      {r.counts === null ? (
        <div role="status" aria-label="Counting" className="grid content-end pt-[26px] pb-6">
          <Open w="100%" h={60} />
        </div>
      ) : r.counts === 'failed' && read.state === 'failed' ? null : r.counts === 'failed' ? (
        <p className="m-0 border-line border-y py-3 text-muted-foreground text-note">
          There is too much to count in this time. The newest lines are below. A shorter time, or
          one log, is counted.
        </p>
      ) : (
        <LookVolume
          bars={r.bars}
          marks={r.marks}
          picked={look.between}
          onPick={(between) => {
            if (between !== null) onLive(false)
            onLook({ between })
          }}
        />
      )}
      <div className="mt-4 hidden items-center justify-between max-rail:flex">
        {liveSwitch}
        <LogMenu source={source} look={look} />
      </div>
      <div
        className={cn(
          'mt-[26px] grid grid-cols-[minmax(0,1fr)] gap-x-6 @min-[60rem]/log:gap-x-8 max-rail:mt-3',
          open && wide
            ? '@min-[40rem]/log:grid-cols-[minmax(0,1fr)_272px] @min-[60rem]/log:grid-cols-[168px_minmax(0,1fr)_304px]'
            : '@min-[60rem]/log:grid-cols-[168px_minmax(0,1fr)]',
        )}
      >
        <div className="@max-[60rem]/log:hidden">{facets}</div>
        <div className="min-w-0">
          <div className="flex min-h-[30px] flex-wrap items-center gap-x-2.5 gap-y-2">
            {chips.map((c) => (
              <button
                key={c.says}
                type="button"
                title="Take it away"
                onClick={c.drop}
                className="inline-flex h-[30px] max-w-full cursor-pointer items-center gap-2 rounded-lg border-0 bg-transparent pr-2 pl-3 text-foreground text-note shadow-edge hover:bg-pick max-rail:h-11"
              >
                <span className="truncate">{c.says}</span>
                <Icon name="close" className="flex-none" />
              </button>
            ))}
            {chips.length > 0 && (
              <button
                type="button"
                onClick={r.clear}
                className={cn(ALL, 'underline decoration-edge underline-offset-4 hover:underline')}
              >
                Clear
              </button>
            )}
            <span className="ml-auto flex items-baseline gap-3 text-muted-foreground text-note tabular-nums max-rail:ml-0 max-rail:w-full max-rail:justify-between">
              {r.lines.length > 0 && (
                <span>{`${r.view === 'lines' ? 'Newest first.' : 'Most often first, in the newest'} ${shown}`}</span>
              )}
              {(r.lines.length > 0 || r.view === 'repeats') && (
                <button
                  type="button"
                  className={cn(ALL, 'text-foreground')}
                  onClick={() => {
                    r.setView(r.view === 'lines' ? 'repeats' : 'lines')
                    r.setOpen(null)
                  }}
                >
                  {r.view === 'lines' ? 'What repeats' : 'Every line'}
                </button>
              )}
            </span>
          </div>
          {read.gap && (
            <p className="m-0 mt-2 text-muted-foreground text-note">
              Lines came faster than they could be shown: some are missing here.
            </p>
          )}
          {read.state === 'failed' ? (
            <Unread
              again={read.again}
              why="The lines do not come now. The rest of the page stands."
            />
          ) : read.state === 'reading' && r.lines.length === 0 ? (
            <Coming />
          ) : r.shown.length === 0 ? (
            <None
              narrowed={r.narrowed}
              onClear={r.clear}
              longer={r.longer?.label}
              onLonger={() => r.longer !== undefined && onLook({ range: r.longer.value })}
            />
          ) : (
            <LookLines
              runs={r.view === 'lines' ? r.runs : null}
              kinds={r.kinds}
              source={source}
              find={look.find}
              open={r.open}
              onOpen={(one) => r.setOpen((was) => (was === one ? null : one))}
              busy={read.state === 'reading'}
            />
          )}
          {r.lines.length > 0 && read.state !== 'failed' && read.before !== 'none' && (
            <Button
              variant="outline"
              className="mt-[18px]"
              disabled={read.before === 'reading'}
              onClick={read.older}
            >
              Show older lines
            </Button>
          )}
        </div>
        {r.row !== undefined && (
          <LookLinePanel
            key={r.row.id}
            row={r.row}
            source={r.row.source ?? source}
            who={who(r.row.source ?? source)}
            like={r.kinds.find((k) => k.like === r.row?.like)}
            onRepeat={() => {
              r.setView('repeats')
              r.setOpen(r.row?.like ?? null)
            }}
            {...frame}
            {...r.go}
          />
        )}
        {r.kind !== undefined && (
          <LookRepeatPanel
            key={r.kind.like}
            r={r.kind}
            who={who(r.kind.row.source ?? source)}
            onFind={r.go.onFind}
            {...frame}
          />
        )}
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
    </div>
  )
}

/** What the lines are narrowed by, each with the way to take it away. */
function chipsOf(
  look: Look,
  picks: readonly Pick1[],
  onLook: (look: Partial<Look>) => void,
  onPicks: (picks: Pick1[]) => void,
): { says: string; drop: () => void }[] {
  const { between, levels } = look
  const groups = new Map<string, Pick1[]>()
  for (const p of picks) {
    const key = `${p.not ? 'Not ' : ''}${nameOf(p.key)}`
    groups.set(key, [...(groups.get(key) ?? []), p])
  }
  return [
    ...(between === null
      ? []
      : [
          {
            says: `Time: ${clockAt(between[0])} to ${clockAt(between[1])}`,
            drop: () => onLook({ between: null }),
          },
        ]),
    ...(levels.length === 0
      ? []
      : [
          {
            says: `Level: ${LEVEL_PICKS.filter((l) => levels.includes(l.id))
              .map((l) => l.label)
              .join(', ')}`,
            drop: () => onLook({ levels: [] }),
          },
        ]),
    ...[...groups].map(([key, its]) => ({
      says: `${key}: ${its.map(partSays).join(', ')}`,
      drop: () => onPicks(picks.filter((p) => !its.includes(p))),
    })),
  ]
}

const Coming = () => (
  <div role="status" aria-label="Reading the lines" className="grid gap-[10px] pt-11">
    {Array.from({ length: 12 }, (_, i) => (
      // biome-ignore lint/suspicious/noArrayIndexKey: they are all the same.
      <div key={i} className="flex gap-2.5">
        <Open w={82} h={12} className="flex-none" />
        <Open w={40} h={12} className="flex-none" />
        <Open w={`${String(48 - ((i * 17) % 30))}%`} h={12} />
      </div>
    ))}
  </div>
)

function None({
  narrowed,
  onClear,
  longer,
  onLonger,
}: {
  narrowed: boolean
  onClear: () => void
  longer: string | undefined
  onLonger: () => void
}) {
  return (
    <div className="mt-3 max-w-[460px] border-line border-t py-8">
      <h2 className="m-0 text-section">{narrowed ? 'No line is like that' : 'No lines'}</h2>
      <p className="m-0 mt-1 text-muted-foreground text-ui">
        {narrowed
          ? `Nothing in this time fits what you chose.${longer === undefined ? '' : ' Clear it, or look further back.'}`
          : 'It wrote nothing in this time.'}
      </p>
      <div className="mt-[18px] flex flex-wrap gap-2.5">
        {narrowed && (
          <Button variant="outline" onClick={onClear}>
            Clear
          </Button>
        )}
        {longer !== undefined && (
          <Button variant="outline" onClick={onLonger}>{`Look back ${longer}`}</Button>
        )}
      </div>
    </div>
  )
}
