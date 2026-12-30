import { cn } from '@daedalus/ui/lib/cn'
import { either } from '@daedalus/ui/look/on'
import { useState } from 'react'
import { championIcon, itemIcon, profileIcon } from './board'
import { kda } from './form'

// The small pieces every League board draws: a champion's face, an item, a
// result, a KDA. The pictures come from Riot's public CDNs; one that does
// not load becomes the champion's initial, never a broken glyph.

/** A champion's face, by id; its initial when there is no id or no picture. */
export function ChampIcon({
  id,
  name,
  size = 28,
  dim = false,
}: {
  id: number | null
  name: string | null
  size?: number
  dim?: boolean
}) {
  const [failed, setFailed] = useState(false)
  const box = either(
    'flex-none overflow-hidden rounded-md bg-lifted ring-1 ring-hairline',
    'flex-none overflow-hidden',
  )
  if (id === null || id <= 0 || failed) {
    return (
      <span
        className={cn(box, 'grid place-items-center text-axis text-muted-foreground')}
        style={{ width: size, height: size }}
        title={name ?? undefined}
      >
        {(name ?? '?').charAt(0)}
      </span>
    )
  }
  return (
    <img
      className={cn(box, dim && 'opacity-40 grayscale')}
      src={championIcon(id)}
      alt={name ?? ''}
      title={name ?? undefined}
      width={size}
      height={size}
      loading="lazy"
      onError={() => setFailed(true)}
    />
  )
}

/** How far a champion is, on the corner of its picture. */
export const LEVEL = either(
  'absolute -right-1 -bottom-1 rounded-full bg-background px-1 text-axis tabular-nums ring-1 ring-hairline',
  'absolute -right-1 -bottom-1 bg-background px-1 text-axis tabular-nums leading-[14px]',
)

/** The summoner's profile icon, round. */
export function ProfileIcon({ id, size = 44 }: { id: number | null; size?: number }) {
  const [failed, setFailed] = useState(false)
  if (id === null || failed) return null
  return (
    <img
      className={either('flex-none rounded-full ring-1 ring-hairline', 'flex-none')}
      src={profileIcon(id)}
      alt=""
      width={size}
      height={size}
      onError={() => setFailed(true)}
    />
  )
}

/** A row of item slots; an empty slot keeps its place. */
export function Items({ ids, patch }: { ids: number[]; patch: string | null }) {
  return (
    <span className="inline-flex gap-0.5">
      {ids.map((id, i) => (
        // Slots, not items: the same item twice is two slots.
        // biome-ignore lint/suspicious/noArrayIndexKey: a slot is its place
        <ItemSlot key={i} id={id} patch={patch} />
      ))}
    </span>
  )
}

function ItemSlot({ id, patch }: { id: number; patch: string | null }) {
  const [failed, setFailed] = useState(false)
  const box = either(
    'size-[22px] flex-none rounded-sm bg-lifted ring-1 ring-hairline',
    'size-[22px] flex-none bg-pick',
  )
  if (id === 0 || patch === null || failed) return <span className={box} />
  return (
    <img
      className={box}
      src={itemIcon(id, patch)}
      alt=""
      width={22}
      height={22}
      loading="lazy"
      onError={() => setFailed(true)}
    />
  )
}

/** Victory or defeat, as the client says it. */
export function Result({ result }: { result: 'win' | 'loss' | null | string }) {
  if (result === 'win') return <span className="font-semibold">Won</span>
  if (result === 'loss') return <span className="text-muted-foreground">Lost</span>
  return null
}

export { kda }

/** "7 / 2 / 9" with its ratio under it. */
export function KdaCell({ k, d, a }: { k: number | null; d: number | null; a: number | null }) {
  return (
    <span className="flex flex-col items-end leading-tight">
      <span className="tabular-nums">
        {k ?? '—'} / {d ?? '—'} / {a ?? '—'}
      </span>
      <span className="text-axis text-muted-foreground tabular-nums">{kda(k, d, a)} KDA</span>
    </span>
  )
}

/** The phases of the client, in words. */
export const PHASE: Record<string, string> = {
  None: 'In the client',
  Lobby: 'In a lobby',
  Matchmaking: 'In queue',
  ReadyCheck: 'Match found',
  ChampSelect: 'Champion select',
  GameStart: 'Loading',
  InProgress: 'In game',
  Reconnect: 'Reconnecting',
  WaitingForStats: 'Waiting for stats',
  PreEndOfGame: 'Game over',
  EndOfGame: 'Game over',
}
