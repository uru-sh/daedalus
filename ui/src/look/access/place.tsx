import { type RefObject, useEffect, useRef, useState } from 'react'
import type { Fade, Hour, Scene, Where } from '../../../../look/scene/scene'
import { useResolvedScheme } from '../../lib/scheme'
import type { Scheme } from '../../lib/theme'

// The place at the river's mouth, before anybody is known: no home has said yet where its sun is, so
// the hour goes by light and dark alone.

/** What is chosen by the width of the window. */
type Shapes = { wide: Where; mid?: Where; phone: Where }

const WORDS = 'h1, h2, p, form, label, a, button, small, code, [data-quiet]'

const shapeOf = (s: Shapes): Where =>
  matchMedia('(width < 45rem)').matches
    ? s.phone
    : s.mid !== undefined && matchMedia('(width <= 1240px)').matches
      ? s.mid
      : s.wide

export function Place({
  shapes,
  light,
  lamp = true,
  computers,
  fade,
  keep,
  scheme = 'system',
  className,
}: {
  shapes: Shapes
  /** The hour while the page is light; dark is night. */
  light: Hour
  lamp?: boolean
  computers: readonly boolean[]
  fade: Partial<Record<Where, Fade>>
  /** The words the picture keeps away from. */
  keep: RefObject<HTMLElement | null>
  /** What the person chose; before anybody is known, as the computer is. */
  scheme?: Scheme
  className?: string
}) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const scene = useRef<Scene | null>(null)
  const [where, setWhere] = useState(() => shapeOf(shapes))
  const hour = useResolvedScheme(scheme) === 'dark' ? 'night' : light
  const lit = computers.map(Number).join('')

  useEffect(() => {
    const look = () => setWhere(shapeOf(shapes))
    addEventListener('resize', look)
    return () => removeEventListener('resize', look)
  }, [shapes])

  useEffect(() => {
    let live = true
    const now = () => ({
      place: where,
      hour,
      lamp,
      computers: [...lit].map((c) => c === '1'),
      fade: { ...fade[where], words: [...(keep.current?.querySelectorAll(WORDS) ?? [])] },
    })
    if (scene.current !== null) scene.current.set(now())
    else
      void import('../../../../look/scene/scene').then(
        (m) => {
          if (live && canvas.current !== null) scene.current = new m.Scene(canvas.current, now())
        },
        // Without it the page is the same page.
        () => undefined,
      )
    // The words can change under it: a form that opens, a sentence that says why not.
    const grown = new ResizeObserver(() => scene.current?.set(now()))
    if (keep.current !== null) grown.observe(keep.current)
    return () => {
      live = false
      grown.disconnect()
    }
  }, [where, hour, lamp, lit, fade, keep])
  useEffect(
    () => () => {
      scene.current?.stop()
      scene.current = null
    },
    [],
  )
  return (
    <div aria-hidden="true" className={className}>
      <canvas ref={canvas} className="flex-none" />
    </div>
  )
}
