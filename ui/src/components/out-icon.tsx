import { cn } from '../lib/cn'
import { ArrowUpRight as ArrowUpRightIcon } from './ui/signs'

/** After the name of something that opens elsewhere. */
export function OutIcon({ className }: { className?: string }) {
  return (
    <ArrowUpRightIcon
      aria-hidden="true"
      className={cn('inline size-[1.1em] flex-none align-[-0.18em] text-faint', className)}
    />
  )
}
