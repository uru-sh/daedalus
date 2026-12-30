import { type ReactNode, useRef } from 'react'
import type { Fade, Where } from '../../../../look/scene/scene'
import { cn } from '../../lib/cn'
import { Name } from '../dots'
import { Place } from './place'

// The pages outside the frame in the new look: the whole place, and the words at its left.

const SHAPES = { wide: 'wide', phone: 'tall' } as const
const FADE: Partial<Record<Where, Fade>> = {
  wide: { left: 0, foot: 0, soft: 44 },
  tall: { left: 0, foot: 0, soft: 26 },
}
const SOME = [true, true, true, false]
const NONE = [false, false, false, false]

export type GateProps = {
  /** Room for rows with a button at their end: then there is no picture. */
  wide?: boolean
  title: string
  lede?: ReactNode
  place?: string
  /** Nobody answers: the lamp is out and no window is lit. */
  dark?: boolean
  children?: ReactNode
}

export function GatePage({ wide = false, title, lede, place, dark = false, children }: GateProps) {
  const words = useRef<HTMLDivElement>(null)
  return (
    <main
      data-place={place}
      className="relative isolate min-h-dvh overflow-hidden bg-background px-10 pt-[calc(28px+var(--inset-top))] pb-16 text-foreground max-rail:px-6 max-rail:pt-[calc(28px+var(--inset-top))]"
    >
      {!wide && (
        <Place
          shapes={SHAPES}
          light="day"
          lamp={!dark}
          computers={dark ? NONE : SOME}
          fade={FADE}
          keep={words}
          className="absolute inset-0 -z-10 flex items-start justify-end overflow-hidden [&>canvas]:mt-auto"
        />
      )}
      <Name />
      <div
        ref={words}
        className={cn(
          'ml-[72px] max-rail:ml-0',
          wide
            ? 'mt-16 max-w-[640px] max-rail:mt-10'
            : 'mt-[clamp(40px,14dvh,128px)] w-[300px] max-w-full max-rail:mt-16 max-rail:w-auto [&_[data-slot=input]]:bg-background',
        )}
      >
        {/* In a window higher than the picture its sky ends softly, as beside a word. */}
        {!wide && (
          <div
            data-quiet
            aria-hidden="true"
            className="pointer-events-none absolute inset-x-0 bottom-[900px] hidden max-rail:bottom-[844px] [@media(min-height:940px)]:block"
          >
            <div className="h-1" />
          </div>
        )}
        <h1 className="m-0 font-light text-[56px] leading-[60px] tracking-[-0.03em] [overflow-wrap:anywhere] max-rail:text-[44px] max-rail:leading-12">
          {title}
        </h1>
        {lede !== undefined && (
          <p className="m-0 mt-2 text-[16px] leading-6 [overflow-wrap:anywhere]">{lede}</p>
        )}
        <div className="mt-7 flex flex-col gap-[18px]">{children}</div>
      </div>
    </main>
  )
}
