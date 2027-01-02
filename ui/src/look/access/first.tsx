import { getRouteApi } from '@tanstack/react-router'
import { type ReactNode, useRef } from 'react'
import type { Fade, Where } from '../../../../look/scene/scene'
import type { OwnHome } from '../../host/controller/generated'
import { cn } from '../../lib/cn'
import { Name } from '../dots'
import { Place } from './place'

// Where a home without a domain begins, in the new look: the place at dawn with one window lit, then
// what can run here, a phone, and the other computers.

const root = getRouteApi('__root__')
const SHAPES = { wide: 'home', mid: 'homes', phone: 'phone' } as const
const FADE: Partial<Record<Where, Fade>> = {
  home: { foot: 16, left: 110, soft: 30 },
  homes: { foot: 16, left: 64, soft: 30 },
  phone: { foot: 22, left: 0, soft: 16 },
}
const ONE = [true]

export function FirstPage({
  home,
  here,
  runs,
  stops,
  acts,
  children,
}: {
  home: OwnHome
  /** "Attic", "this Mac". */
  here: string
  runs: boolean
  /** None of them starts. */
  stops: boolean
  acts: ReactNode
  children: ReactNode
}) {
  const words = useRef<HTMLDivElement>(null)
  const { theme } = root.useLoaderData()
  const page = (
    <div className="relative isolate" data-place="start#Your home">
      <Place
        shapes={SHAPES}
        light="dawn"
        scheme={theme.scheme}
        computers={ONE}
        fade={FADE}
        keep={words}
        className={cn(
          'absolute -top-(--page-top) right-[calc(-1*var(--page-right))] left-[calc(-1*var(--page-left))] -z-10 flex justify-end overflow-hidden',
          // On a phone the words stand over the lighthouse and not in it.
          home.server
            ? 'max-rail:top-[calc(28px-var(--page-top))]'
            : 'max-[77.5rem]:top-[calc(60px-var(--page-top))] max-rail:top-[calc(124px-var(--page-top))]',
        )}
      />
      <header
        className={cn(
          'min-h-[400px]',
          home.server ? 'max-rail:min-h-[374px]' : 'max-[77.5rem]:min-h-[470px]',
        )}
      >
        <div ref={words} className="inline-block max-w-[34rem]">
          {!home.server && (
            <div data-quiet className="mb-14 max-rail:mb-8">
              <Name />
            </div>
          )}
          <h1
            data-page-title
            className="m-0 text-[56px] leading-[60px] max-rail:text-[44px] max-rail:leading-12"
          >
            Home
          </h1>
          <p className="mt-3 mb-0 text-[16px] leading-6 [overflow-wrap:anywhere]">
            {runs
              ? `Your apps run on ${home.computer}.`
              : stops
                ? `This is ${home.computer}.`
                : `${home.computer} is ready.`}
          </p>
          <p className="m-0 text-pretty text-[16px] text-muted-foreground leading-6" data-only-here>
            This lives only on {here}. If it breaks, what you keep here is gone.
          </p>
          {acts !== null && <div className="mt-5">{acts}</div>}
        </div>
      </header>
      <div className="grid max-w-[1400px] grid-cols-2 gap-x-12 gap-y-10 max-[62.5rem]:grid-cols-1 [&>*]:min-w-0">
        {children}
      </div>
    </div>
  )
  if (home.server) return page
  return (
    <main className="min-h-dvh overflow-hidden bg-background pt-[calc(var(--page-top)+var(--inset-top))] pr-(--page-right) pb-16 pl-(--page-left) text-foreground">
      {page}
    </main>
  )
}
