import { Archive, Clock3, CloudOff } from 'lucide-react'
import { useCut } from '../../../components/cut'
import { Face, Row, Rows } from '../../../components/home/rows'
import { LogBoard, type LogNeighbour } from '../../../components/logs'
import { PageState } from '../../../components/parts'
import { useNow } from '../../../components/poll'
import {
  CELL_MONO,
  CELL_NAME,
  CELL_QUIET,
  CELL_SUB,
  TABLE,
  TABLE_EMPTY,
  TABLE_HEAD,
  TABLE_ROW,
} from '../../../components/table'
import { Dot, Section } from '../../../components/viz'
import { cn } from '../../../lib/cn'
import type { ReplicationPair } from '../../../lib/dashboard/host-facts'
import { bytes, num } from '../../../lib/format'
import { whenOf } from '../../../lib/home'
import { UNKNOWN } from '../../../look/server/none'
import type { SystemData } from '../data'
import { copyOf, holds } from './holds'
import { SYSTEM_SNAPSHOT } from './shared'
import { agoOf, LATE } from './storage'

// Server › Storage › Backups: what is copied and when, what is not, and how far back each place goes.

type Backups = Extract<SystemData, { tab: 'backups' }>

const N = 'text-right tabular-nums'
const PAIR = cn(
  'grid items-center gap-x-6',
  'grid-cols-[minmax(0,1.2fr)_minmax(0,1.2fr)_7rem_8rem]',
  '@max-[40rem]/table:grid-cols-[minmax(0,1fr)_auto]',
)
const COVER = cn(
  'grid items-center gap-x-6',
  'grid-cols-[minmax(0,1.2fr)_minmax(0,1.2fr)_7rem_8rem]',
  '@max-[40rem]/table:grid-cols-[minmax(0,1fr)_6rem]',
)
const MID = '@max-[40rem]/table:hidden'

/** What has no copy anywhere, whatever the disks say. */
const NOT_COPIED = [
  {
    icon: CloudOff,
    name: 'Outside the house',
    what: 'Nothing. A fire or a thief takes both disks',
  },
  {
    icon: Archive,
    name: 'Certificates',
    what: 'acme.json. They are asked for again, a few a week',
  },
  { icon: Archive, name: 'Blocked names', what: 'gravity.db. The lists added by hand in Pi-hole' },
]

/** The lines of what makes one copy. */
const copier = (p: ReplicationPair, unit: string): LogNeighbour => ({
  source: { unit },
  label: holds(p.source),
  role: `the ${copyOf(p.source).replace(/^C/, 'c')}`,
  note: 'It runs every hour and writes only what went wrong. No lines is a good sign: look at the time of the last copy above.',
})

export function BackupsView({ d }: { d: Backups }) {
  const now = useNow(true)
  const late = d.pairs.filter((p) => (p.lagSeconds ?? LATE + 1) > LATE)
  const at = d.pairs.map((p) => p.targetAt).filter((x) => x !== null)
  const places = [
    ...d.coverage.map((c) => ({ ...c, kept: true })),
    ...d.unsnapshotted.map((c) => ({ ...c, snapshots: 0, kept: false })),
  ]
  const { shown, more } = useCut(places, 12)
  const [first, ...others] = d.pairs.flatMap((p) => (p.unit === null ? [] : [copier(p, p.unit)]))
  return (
    <>
      <PageState>
        <span className="inline-flex items-center gap-2">
          <Dot state={d.pairs.length === 0 || late.length > 0 ? 'warn' : 'ok'} />
          {d.pairs.length === 0
            ? 'Nothing is copied'
            : late.length > 0
              ? `${late.map((p) => holds(p.source)).join(' and ')}: the copy is late`
              : now === null || at.length === 0
                ? 'Copied every hour'
                : `Everything was copied ${agoOf(Math.min(...at), now)}`}
        </span>
      </PageState>

      <Section
        title="Copied every hour"
        note={`${bytes(d.totalReplicatedBytes)}, from the system disk to the media disk`}
      >
        <ul className={TABLE} aria-label="Copied every hour">
          <li aria-hidden="true" className={cn(PAIR, TABLE_HEAD)}>
            <span>What</span>
            <span className={MID}>To</span>
            <span className={cn(N, MID)}>Older moments</span>
            <span className={N}>Copied</span>
          </li>
          {d.pairs.length === 0 && <li className={TABLE_EMPTY}>Nothing is copied</li>}
          {d.pairs.map((p) => (
            <li key={p.target} className={cn(PAIR, TABLE_ROW)}>
              <span className="min-w-0">
                <span className={cn(CELL_NAME, 'block')}>{holds(p.source)}</span>
                <span className={cn(CELL_MONO, 'block')}>{p.source}</span>
              </span>
              <span className={cn(CELL_MONO, MID)} title={p.target}>
                {p.target}
              </span>
              <span className={cn(CELL_QUIET, N, MID)}>{num(p.targetSnapshots)}</span>
              <span
                className={cn(
                  N,
                  'inline-flex items-center justify-end gap-2 text-foreground text-ui',
                )}
              >
                {late.includes(p) && <Dot state="warn" />}
                {p.targetAt === null || now === null ? UNKNOWN : whenOf(p.targetAt, now)}
              </span>
            </li>
          ))}
        </ul>
        <p className="explain">
          The copy is a mirror, not an archive: what is thrown away here is thrown away there an
          hour later. It takes the moments that were kept anyway, so up to an hour behind is right.
        </p>
      </Section>

      <Section title="Not copied" className="mt-11">
        <Rows label="Not copied">
          {NOT_COPIED.map((x) => (
            <Row key={x.name} face={<Face icon={x.icon} />} name={x.name} what={x.what} />
          ))}
        </Rows>
        <p className="explain">
          The two disks are in one computer, on one shelf. The copy survives a broken disk. It does
          not survive a fire, a thief, or a mistake that reaches both.
        </p>
      </Section>

      <Section
        title="Older moments"
        note={`${num(d.coverage.length)} places can go back in time, ${num(d.unsnapshotted.length)} cannot`}
        className="mt-11"
      >
        <ul className={TABLE} aria-label="Older moments">
          <li aria-hidden="true" className={cn(COVER, TABLE_HEAD)}>
            <span>What</span>
            <span className={MID}>Name</span>
            <span className={cn(N, MID)}>Moments</span>
            <span className={N}>In all</span>
          </li>
          {shown.map((c) => (
            <li key={c.name} className={cn(COVER, TABLE_ROW)}>
              <span className="min-w-0">
                <span className={cn(CELL_NAME, 'block')}>
                  {c.name.split('/').length > 2 ? copyOf(c.name) : holds(c.name)}
                </span>
                <span className={cn(CELL_SUB, 'hidden @max-[40rem]/table:block')}>
                  {c.kept ? `${num(c.snapshots)} moments` : 'None, on purpose'}
                </span>
              </span>
              <span className={cn(CELL_MONO, MID)}>{c.name}</span>
              <span className={cn(CELL_QUIET, N, MID)}>{c.kept ? num(c.snapshots) : 'None'}</span>
              <span className={cn(N, 'text-foreground')}>{bytes(c.usedBytes)}</span>
            </li>
          ))}
        </ul>
        {more}
        <p className="explain">
          <Clock3 aria-hidden="true" className="mr-1.5 inline size-3.5 align-[-2px]" />A moment is
          kept every 15 minutes, every hour and every day, and the oldest goes when a new one comes.
          Places with none hold what can be fetched or made again, such as films and programs.
        </p>
      </Section>

      {first !== undefined && (
        <LogBoard
          source={first.source}
          title={`What the ${first.role.replace(/^the /, '')} wrote`}
          neighbours={[...others, SYSTEM_SNAPSHOT]}
        />
      )}
    </>
  )
}
