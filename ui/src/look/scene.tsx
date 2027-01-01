import { getRouteApi } from '@tanstack/react-router'
import { type PointerEvent, type RefObject, useEffect, useRef, useState } from 'react'
import { type City, hourIn, words } from '../../../look/scene/hour'
import { type Hour, Scene, type Where } from '../../../look/scene/scene'
import { TIP } from '../components/shell/tip'
import { useResolvedScheme } from '../lib/scheme'
import type { Computer } from './facts'

// The place at the river's mouth, at the head of Home: its hour is the home's own, its weather says
// whether something is wrong, and each window is a computer.

const root = getRouteApi('__root__')
const AGAIN_MS = 5 * 60_000

/** The hour of the picture, null until the sun of the home's zone is known. */
function useHour(wrong: boolean): Hour | null {
  const data = root.useLoaderData()
  const zone = 'timezone' in data ? data.timezone : 'UTC'
  const dark = useResolvedScheme(data.theme.scheme) === 'dark'
  const [cities, setCities] = useState<Record<string, City> | null>(null)
  const [now, setNow] = useState(() => new Date())
  useEffect(() => {
    void import('../../../look/scene/zones.json').then(
      (m) => setCities(m.default as unknown as Record<string, City>),
      () => setCities({}),
    )
    const timer = setInterval(() => setNow(new Date()), AGAIN_MS)
    return () => clearInterval(timer)
  }, [])
  if (cities === null && !dark && !wrong) return null
  return hourIn(now, zone, cities?.[zone], dark, wrong)
}

const place = (): Where =>
  matchMedia('(width < 45rem)').matches
    ? 'phone'
    : matchMedia('(width <= 1240px)').matches
      ? 'homes'
      : 'home'

/** The part of the picture that gives way to the page, for each of its three shapes. */
const FADE = {
  home: { foot: 16, left: 110, soft: 30 },
  homes: { foot: 16, left: 64, soft: 30 },
  phone: { foot: 22, left: 0, soft: 16 },
}

/** Four windows, none lit: what is there before anything was read. */
const DARK: readonly Computer[] = []

export function Picture({
  computers,
  wrong,
  keep,
}: {
  /** Null before they were read: the lamp is out and no window is lit. */
  computers: readonly Computer[] | null
  wrong: boolean
  /** The words the picture keeps away from. */
  keep: RefObject<HTMLElement | null>
}) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const scene = useRef<Scene | null>(null)
  const [where, setWhere] = useState(place)
  const [over, setOver] = useState<{ x: number; y: number; name: string } | null>(null)
  const hour = useHour(wrong)
  const known = computers ?? DARK
  const lit = computers === null ? '0000' : known.map((c) => Number(c.on)).join('')
  const lamp = computers !== null && !wrong
  const loud = keep.current?.textContent

  useEffect(() => {
    const look = () => setWhere(place())
    addEventListener('resize', look)
    return () => removeEventListener('resize', look)
  }, [])
  // biome-ignore lint/correctness/useExhaustiveDependencies: `loud` is another text to keep away from.
  useEffect(() => {
    if (hour === null || canvas.current === null) return
    const shape = FADE[where as keyof typeof FADE] ?? FADE.home
    const look = {
      place: where,
      hour,
      lamp,
      computers: [...lit].map((c) => c === '1'),
      fade: {
        ...shape,
        ...(where === 'phone' && wrong ? { top: [0, 26] as [number, number] } : {}),
        words: [...(keep.current?.children ?? [])],
      },
    }
    if (scene.current === null) scene.current = new Scene(canvas.current, look)
    else scene.current.set(look)
  }, [hour, where, lit, lamp, wrong, loud, keep])
  useEffect(
    () => () => {
      scene.current?.stop()
      scene.current = null
    },
    [],
  )

  const point = (e: PointerEvent<HTMLElement>) => {
    const w = e.pointerType === 'mouse' ? scene.current?.at(e.clientX, e.clientY) : undefined
    const c = w === undefined ? undefined : known[w.i]
    setOver(
      c === undefined
        ? null
        : {
            x: e.clientX,
            y: e.clientY,
            name: `${c.name}: ${c.says === 'No answer' ? 'no answer' : c.says.toLowerCase()}`,
          },
    )
  }
  return (
    <div
      className="absolute -top-(--page-top) right-[calc(-1*var(--page-right))] left-[calc(-1*var(--page-left))] flex justify-end overflow-hidden data-[wrong=true]:max-rail:top-[-14px]"
      data-wrong={wrong}
      aria-busy={computers === null}
      onPointerMove={point}
      onPointerLeave={() => setOver(null)}
    >
      <canvas
        ref={canvas}
        role="img"
        aria-label={words([...known], lamp || computers === null)}
        className="flex-none"
      />
      {over !== null && (
        <span
          aria-hidden="true"
          className={`${TIP} z-[90] -translate-x-1/2 -translate-y-[calc(100%+12px)] whitespace-nowrap`}
          style={{ left: over.x, top: over.y }}
        >
          {over.name}
        </span>
      )}
    </div>
  )
}
