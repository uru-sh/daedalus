import type { ReactNode } from 'react'
import { useNow } from '../../components/poll'
import { useBackups, useDisks } from '../../components/server/reads'
import { Progress } from '../../components/viz'
import { cn } from '../../lib/cn'
import type { ZpoolFacts } from '../../lib/dashboard/host-facts'
import { bytes } from '../../lib/format'
import { FULL, poolName } from '../../lib/pools'
import { holds } from '../../modules/system/view/holds'
import { agoOf, type Pools, useCopied } from '../../modules/system/view/storage'
import { PiecePicture } from '../dots'
import { Open } from '../part'

// Where everything is and where its copy goes: each disk, the way between them, and the one that is missing.

type Disk = { model: string | null; rotationRate: number | null }

/** Whether each disk of a pool turns: those its parts name, or those that turn for a mirror. */
export function disksOf(pool: ZpoolFacts, disks: readonly Disk[]): boolean[] {
  const plain = (s: string) => s.replace(/[^A-Za-z0-9]/g, '').toLowerCase()
  const names = plain(pool.vdevs.map((v) => v.name).join(' '))
  const named = disks.filter((x) => x.model !== null && names.includes(plain(x.model)))
  const mine = named.length > 0 ? named : disks.filter((x) => (x.rotationRate ?? 0) > 0)
  return mine.map((x) => (x.rotationRate ?? 0) > 0)
}

export function StoragePicture({ d }: { d: Pools }) {
  const now = useNow(true)
  const disks = useDisks().value?.disks ?? []
  const copied = useCopied()
  const pairs = useBackups().value?.pairs ?? []
  const from = pairs[0]?.source.split('/')[0]
  const source = d.pools.find((p) => p.name === from) ?? d.pools[0]
  if (source === undefined) return null
  return (
    <div className="mb-10 flex gap-x-6 max-[77.5rem]:flex-col max-[77.5rem]:gap-y-2 max-rail:mb-[30px]">
      <Pool p={source} d={d} disks={disks} />
      {d.pools
        .filter((p) => p !== source)
        .map((p) => (
          <div key={p.name} className="contents">
            <Way
              goes={copied.any}
              over={copied.any ? 'Every hour' : 'Never'}
              under={copied.at !== null && now !== null ? agoOf(copied.at, now) : undefined}
              late={copied.late}
            />
            <Pool p={p} d={d} disks={disks} />
          </div>
        ))}
      <Way goes={false} over="Never" />
      <Place name="Outside the house" picture={<Open w={60} h={60} />}>
        <p className="m-0">No copy</p>
        <p className="m-0 mt-1">A fire or a thief takes both</p>
      </Place>
    </div>
  )
}

const Place = ({
  picture,
  name,
  children,
}: {
  picture: ReactNode
  name: string
  children: ReactNode
}) => (
  <div className="w-[228px] flex-none max-[77.5rem]:grid max-[77.5rem]:w-full max-[77.5rem]:grid-cols-[128px_minmax(0,1fr)] max-[77.5rem]:items-center max-[77.5rem]:gap-x-5 max-rail:grid-cols-[72px_minmax(0,1fr)]!">
    <div className="flex h-16 items-center">{picture}</div>
    <div className="min-w-0 text-muted-foreground text-ui">
      <p className="m-0 mt-3 text-foreground text-section max-[77.5rem]:mt-0">{name}</p>
      {children}
    </div>
  </div>
)

function Pool({ p, d, disks }: { p: ZpoolFacts; d: Pools; disks: readonly Disk[] }) {
  const own = disksOf(p, disks)
  const biggest = d.datasets
    .filter((x) => x.name.split('/').length === 2 && x.name.startsWith(`${p.name}/`))
    .slice(0, 2)
    .map((x, i) => (i === 0 ? holds(x.name) : holds(x.name).toLowerCase()))
  return (
    <Place
      name={poolName(p, d.datasets)}
      picture={own.map((turns, i) => (
        // On a phone two disks are one picture, and the words say that they are two.
        // biome-ignore lint/suspicious/noArrayIndexKey: two of one model are the same picture.
        <span key={i} className={cn(i > 0 && 'max-rail:hidden')}>
          <PiecePicture kind={turns ? 'disk' : 'stick'} size={2} />
        </span>
      ))}
    >
      <p className="m-0">{`${bytes(p.allocBytes)} of ${bytes(p.sizeBytes)}`}</p>
      <div className="my-2">
        <Progress
          pct={p.capacityPct}
          {...(p.capacityPct > FULL ? { tone: 'warn' as const } : {})}
        />
      </div>
      <p className="m-0">
        {p.health !== 'ONLINE' ? (
          <span className="text-bad">{`It has a fault: ${p.health.toLowerCase()}`}</span>
        ) : own.length === 2 ? (
          'Two disks with the same on both'
        ) : (
          biggest.join(' and ')
        )}
      </p>
    </Place>
  )
}

/** The way a copy goes: across, or down where the places stand under each other. */
function Way({
  goes,
  over,
  under,
  late = false,
}: {
  goes: boolean
  over: string
  under?: string | undefined
  late?: boolean
}) {
  const line = goes ? 'border-foreground' : 'border-edge border-dotted'
  return (
    <div className="relative h-16 min-w-0 flex-1 text-center text-note max-[77.5rem]:h-14 max-[77.5rem]:flex-none max-[77.5rem]:pl-[148px] max-[77.5rem]:text-left max-rail:pl-[92px]!">
      <span
        aria-hidden="true"
        className={cn('absolute top-[31px] right-0 left-0 border-t-2 max-[77.5rem]:hidden', line)}
      />
      <span
        aria-hidden="true"
        className={cn('absolute inset-y-2 left-[31px] hidden border-l-2 max-[77.5rem]:block', line)}
      />
      {goes && <Head className="top-6 right-0 max-[77.5rem]:hidden" />}
      {goes && <Head className="bottom-1.5 left-6 hidden rotate-90 max-[77.5rem]:block" />}
      <p className="absolute top-1.5 right-0 left-0 m-0 max-[77.5rem]:static max-[77.5rem]:pt-[9px]">
        {over}
      </p>
      {under !== undefined && (
        <p
          className={cn(
            'absolute top-[41px] right-0 left-0 m-0 max-[77.5rem]:static',
            late ? 'text-bad' : 'text-muted-foreground',
          )}
        >
          {under}
        </p>
      )}
    </div>
  )
}

/** The head of an arrow, in steps of two dots. */
const Head = ({ className }: { className: string }) => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 8 8"
    shapeRendering="crispEdges"
    fill="currentColor"
    aria-hidden="true"
    className={cn('absolute', className)}
  >
    <path d="M4 1h1v1h-1zM5 2h1v1h-1zM6 3h1v2h-1zM5 5h1v1h-1zM4 6h1v1h-1z" />
  </svg>
)
