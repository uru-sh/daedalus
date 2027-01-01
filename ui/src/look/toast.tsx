import { useEffect, useRef, useState, useSyncExternalStore } from 'react'
import { Button } from '../components/ui/button'
import { Icon } from './dots'

// What just happened, in one sentence, with one word to press: never a fault, and never the only place
// where something is said.

type Toast = { say: string; press?: { label: string; run: () => void } }

const LASTS_MS = 6_000
let now: Toast | null = null
const heard = new Set<() => void>()
const tell = (next: Toast | null) => {
  now = next
  for (const f of heard) f()
}

export const toast = (t: Toast): void => tell({ ...t })

const useToast = () =>
  useSyncExternalStore(
    (f) => {
      heard.add(f)
      return () => heard.delete(f)
    },
    () => now,
  )

/** Once, in the frame. It goes by itself, and waits while somebody points at it or is in it. */
export function Toasts() {
  const t = useToast()
  const [held, hold] = useState(false)
  const box = useRef<HTMLElement>(null)
  useEffect(() => {
    if (t === null || held) return
    const timer = setTimeout(() => tell(null), LASTS_MS)
    return () => clearTimeout(timer)
  }, [t, held])
  const done = () => {
    hold(false)
    tell(null)
  }
  return (
    <div role="status" className="contents">
      {t !== null && (
        <section
          aria-label="What just happened"
          ref={box}
          onPointerEnter={() => hold(true)}
          onPointerLeave={() => hold(false)}
          onFocus={() => hold(true)}
          onBlur={(e) => {
            if (!box.current?.contains(e.relatedTarget)) hold(false)
          }}
          className="fade-in fixed right-7 bottom-7 z-[80] flex w-[400px] animate-in items-center gap-3 rounded-2xl bg-background py-3 pr-3 pl-[18px] text-foreground text-ui shadow-float duration-[120ms] max-rail:right-3 max-rail:bottom-[94px] max-rail:left-3 max-rail:w-auto"
        >
          <span className="min-w-0 flex-1">{t.say}</span>
          {t.press !== undefined && (
            <Button
              variant="link"
              onClick={() => {
                t.press?.run()
                done()
              }}
            >
              {t.press.label}
            </Button>
          )}
          <Button variant="ghost" size="icon-sm" aria-label="Close" onClick={done}>
            <Icon name="close" />
          </Button>
        </section>
      )}
    </div>
  )
}
