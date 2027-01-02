import type { Says } from '../../lib/app-groups'
import { cn } from '../../lib/cn'

export function State({ says }: { says: Says }) {
  return (
    <span className="flex min-w-0 items-center gap-2 text-muted-foreground text-ui">
      <span className={cn('truncate', says.dot === 'bad' && 'text-bad')}>{says.says}</span>
    </span>
  )
}
