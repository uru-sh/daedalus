import { cn } from '../../lib/cn'
import { type Tone, toneStyle } from '../../lib/tone'
import { either } from '../../look/on'

/** What came of the last thing asked of this computer. */
export function Said({ said }: { said: { text: string; tone: Tone } | null }) {
  if (said === null) return null
  return (
    <p
      role="status"
      style={toneStyle(said.tone)}
      className={cn(
        'fixed right-6 bottom-6 z-50 m-0 max-w-[32rem] whitespace-pre-wrap rounded-2xl px-4 py-3 text-(--tone-ink) text-ui shadow-float [overflow-wrap:anywhere]',
        either(
          'bg-popover',
          'bg-background max-rail:right-3 max-rail:bottom-[94px] max-rail:left-3',
        ),
      )}
    >
      {said.text}
    </p>
  )
}
