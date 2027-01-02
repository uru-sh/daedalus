import { cn } from '../../../../lib/cn'
import type { SourceKind } from '../../../../lib/providers/sources'
import { AccountMark } from '../../../../look/mark'

// The mark of each source outside the house, in the ink around it (OpenAI, Anthropic and OpenRouter
// from simple-icons, CC0). An address of one's own has none: it is the world.

type SourceProps = { kind: SourceKind | null; className?: string; tile?: boolean }

/** As large as `className` says; `tile` stands it on a ground, for a row or a panel's title. */
export const SourceMark = ({ kind, className }: SourceProps) => (
  <span aria-hidden="true" className={cn('grid flex-none place-items-center', className)}>
    <AccountMark id={kind ?? 'compatible'} size={32} />
  </span>
)
