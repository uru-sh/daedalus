import { Link } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { disksOf } from '../components/device/view'
import { usePools } from '../components/server/reads'
import { cn } from '../lib/cn'
import { bytes } from '../lib/format'
import { fetchNodeSystemFn } from '../server/machines'
import type { Computer } from './facts'
import { Level } from './graph'
import { All, LEADS, LINES, Open, Part, Unread } from './part'
import { useVerdict } from './reads'

// The computers on Home, each with how full it is.

type Room = { used: number; total: number }

/** How full each computer's disks are: the home's from its pools, another's from its own report. */
function useRooms(computers: readonly Computer[]): ReadonlyMap<string | null, Room> {
  const { value: pools } = usePools()
  const [rooms, setRooms] = useState<ReadonlyMap<string | null, Room>>(new Map())
  const ids = computers.flatMap((c) => c.id ?? []).join(' ')
  useEffect(() => {
    let live = true
    for (const id of ids.split(' ').filter(Boolean))
      fetchNodeSystemFn({ data: { id } }).then(
        (d) => {
          const disks = d?.telemetry == null ? [] : disksOf(d.telemetry)
          const total = disks.reduce((n, x) => n + (x.total_bytes ?? 0), 0)
          const free = disks.reduce((n, x) => n + (x.free_bytes ?? 0), 0)
          if (live && total > 0) setRooms((m) => new Map(m).set(id, { used: total - free, total }))
        },
        // A computer that says nothing of its disks has no bar.
        () => undefined,
      )
    return () => {
      live = false
    }
  }, [ids])
  const size = pools?.pools.reduce((n, p) => n + p.sizeBytes, 0) ?? 0
  if (size === 0) return rooms
  const used = pools?.pools.reduce((n, p) => n + p.allocBytes, 0) ?? 0
  return new Map(rooms).set(null, { used, total: size })
}

/** "9.8 of 22 TB": one unit where both have it. */
export function amount({ used, total }: Room): string {
  const [a, b] = [bytes(used), bytes(total)]
  const unit = b.split(' ').at(-1)
  return a.endsWith(` ${unit ?? ''}`) ? `${a.split(' ')[0] ?? a} of ${b}` : `${a} of ${b}`
}

export function Computers({
  computers,
  failed,
}: {
  computers: readonly Computer[] | null
  failed: boolean
}) {
  const rooms = useRooms(computers ?? [])
  return (
    <Part
      title="Computers"
      place="home#Computers"
      aside={
        <All to={{ to: '/computers' }}>
          {computers === null ? 'All' : `All ${String(computers.length)}`}
        </All>
      }
    >
      {failed ? (
        <Unread again={() => void useVerdict.again()} />
      ) : (
        <ul className={LINES}>
          {computers === null
            ? [0, 1, 2, 3].map((i) => (
                <li key={i} className={PC}>
                  <Open w={64} h={12} />
                  <Open w="100%" h={8} />
                  <Open w={72} h={12} className="justify-self-end" />
                </li>
              ))
            : computers.map((c) => {
                const room = rooms.get(c.id)
                return (
                  <li key={c.id ?? 'home'}>
                    <Link
                      {...(c.id === null
                        ? { to: '/computers/home' }
                        : { to: '/computers/$id', params: { id: c.id } })}
                      className={cn(LEADS, PC, 'hover:[&>b]:underline')}
                    >
                      <b className="truncate font-normal">{c.name}</b>
                      <span className="min-w-0 overflow-hidden">
                        {room !== undefined && <Level full={room.used / room.total} off={!c.on} />}
                      </span>
                      <span
                        className={cn(
                          'text-right text-note',
                          c.says === 'No answer' ? 'text-bad' : 'text-muted-foreground',
                        )}
                      >
                        {c.says !== 'On' ? c.says : room === undefined ? 'On' : amount(room)}
                      </span>
                    </Link>
                  </li>
                )
              })}
        </ul>
      )}
    </Part>
  )
}
const PC =
  'grid min-h-11 grid-cols-[96px_minmax(0,1fr)_104px] items-center gap-x-3.5 text-foreground text-ui'
