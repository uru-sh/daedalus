import type { ReactNode } from 'react'
import { Dot, type DotState } from '../components/viz'
import { cn } from '../lib/cn'
import { Facts } from './app-facts'
import { Icon } from './dots'

export { Facts }

/** How a thing is: its word, red when it is a fault. */
export const Is = ({ state, children }: { state: DotState; children: ReactNode }) => (
  <span className={state === 'bad' ? 'text-bad' : undefined}>{children}</span>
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

/** How long a question waits for its answer: it is a dialog, and never leaves by itself. */
export const ASK_MS = 2 ** 31 - 1
