import type { ReactNode } from 'react'
import { ARM_MS } from '../components/armed-confirm'
import {
  Detail as OldDetail,
  DetailRow as OldRow,
  DETAIL_ROW as ROW,
} from '../components/service/detail'
import { Dot, type DotState } from '../components/viz'
import { cn } from '../lib/cn'
import { FACT_ROW, Fact, Facts, LookDetail } from './app-facts'
import { Icon } from './dots'
import { either } from './on'

// The shapes an app's pages are made of, before and in the new look.

export const Detail = either(OldDetail, LookDetail)
export const DetailRow = either(OldRow, Fact)
export const DETAIL_ROW = either(ROW, FACT_ROW)
export { Facts }

/** How a thing is: a dot and its word, and in the new look its word alone, red when it is a fault. */
export const Is = either(
  ({ state, children }: { state: DotState; children: ReactNode }) => (
    <>
      <Dot state={state} /> {children}
    </>
  ),
  ({ state, children }: { state: DotState; children: ReactNode }) => (
    <span className={state === 'bad' ? 'text-bad' : undefined}>{children}</span>
  ),
)

/** A line that was checked: a tick, a cross, or room where there is neither. */
export const Ticked = ({ state, className }: { state: DotState; className?: string }) => (
  <span className={cn('grid size-5 flex-none place-items-center', className)}>
    {state === 'ok' ? (
      <Icon name="check" />
    ) : state === 'bad' || state === 'warn' ? (
      <Icon name="close" className={state === 'bad' ? 'text-bad' : 'text-muted-foreground'} />
    ) : state === 'run' ? (
      <Dot state="run" />
    ) : null}
  </span>
)

/** The dot at the start of a line whose word stands at its end. The new look has the word alone. */
export const LeadDot = either<(p: { state: DotState }) => ReactNode>(
  ({ state }: { state: DotState }) => (
    <span className="mt-2 flex self-start">
      <Dot state={state} />
    </span>
  ),
  () => null,
)

/** How long a question waits for its answer: in the new look it is a dialog, and never leaves by itself. */
export const ASK_MS = either(ARM_MS, 2 ** 31 - 1)
