import { Link, useRouter } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import type { Standing, View } from '../../components/device/view'
import { standing } from '../../components/device/view'
import { Inside, WayUp } from '../../components/place-head'
import { type At, deviceTo } from '../../components/shell/open'
import { Button } from '../../components/ui/button'
import { cn } from '../../lib/cn'
import type { NodeRow } from '../../lib/repo/nodes'
import { ComputerPicture } from '../dots'
import { Open } from '../part'
import { howIs, kindFor, type Shape, whatIs } from './facts'

/** The head of a computer, a phone or a watch, on each of its pages: its picture, its name, how it is. */
export function LookFrame({
  at,
  state,
  shape,
  aside,
  children,
}: {
  at: At & { kind: 'device' }
  state: Standing | null
  shape?: Pick<Shape, 'form' | 'model'>
  aside?: ReactNode
  children: ReactNode
}) {
  const it = { os: at.os, name: at.name, ...shape }
  const kind = kindFor(it)
  const wrong = state?.dot === 'bad' || state?.dot === 'warn'
  return (
    <>
      <WayUp at={at} />
      <header className="mb-7 flex flex-wrap items-center gap-x-6 gap-y-5 max-rail:items-start max-rail:gap-x-5">
        <span className="max-rail:hidden">
          <ComputerPicture kind={kind} size={3} />
        </span>
        <span className="rail:hidden">
          <ComputerPicture kind={kind} size={2} />
        </span>
        <div className="min-w-0 flex-1">
          <h1
            data-page-title
            className="m-0 -ml-[0.05em] text-balance text-title [overflow-wrap:anywhere]"
          >
            {at.name}
          </h1>
          {state === null ? (
            <span aria-busy="true" className="mt-2 flex h-[1.375rem] items-center">
              <Open w={216} h={12} />
            </span>
          ) : (
            <p className="m-0 mt-2 text-muted-foreground text-state">
              {whatIs(it)}.{' '}
              {state.at === undefined ? (
                <span className={cn(wrong ? 'font-medium text-bad' : 'text-foreground')}>
                  {state.words}.
                </span>
              ) : (
                <Link
                  {...deviceTo(at.id, state.at.tab, state.at.part)}
                  className={cn(
                    'underline decoration-1 underline-offset-4 hover:decoration-2',
                    wrong ? 'font-medium text-bad' : 'text-foreground',
                  )}
                >
                  {state.words}.
                </Link>
              )}
              {state.sub !== undefined && ` ${state.sub}`}
            </p>
          )}
        </div>
        {aside !== undefined && (
          <div className="flex flex-none flex-wrap gap-2.5 max-rail:basis-full">{aside}</div>
        )}
      </header>
      <Inside at={at} />
      {children}
    </>
  )
}

const how = (n: NodeRow) => howIs(n, null, Date.now())

/** A computer that is away says since when; one that is on, what there is to do. */
export function lookStanding(v: Pick<View, 'd' | 'here'>): Standing {
  const { node: n } = v.d
  if (n.state === 'approved' && v.here === null && n.connected !== true) {
    const { says, bad } = how(n)
    return { dot: bad ? 'bad' : 'off', words: says }
  }
  const s = standing(v)
  // One that has told nothing of itself is only known to be there.
  return s.dot === 'ok' && s.sub === undefined
    ? { ...s, words: v.d.telemetry === null ? 'Connected' : 'All is well' }
    : s
}

export const lightStanding = (n: NodeRow): Standing => ({ dot: 'off', words: how(n).says })

/** Read again now: the one thing to do from here for a computer that does not answer. */
export function TryAgain() {
  const router = useRouter()
  return <Button onClick={() => void router.invalidate()}>Try again</Button>
}
