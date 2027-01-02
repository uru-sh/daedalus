import { Switch as SwitchPrimitive } from 'radix-ui'
import type { ComponentProps } from 'react'
import { useWaits } from '../../lib/client/waits'
import { cn } from '../../lib/cn'

/** On or off, and it happens at once: a choice that waits for a Save is not this. */
function Switch({ className, ...props }: ComponentProps<typeof SwitchPrimitive.Root>) {
  const waits = useWaits(props.disabled ?? false)
  return (
    <SwitchPrimitive.Root
      data-slot="switch"
      className={cn(
        'peer relative inline-flex h-6 w-10 shrink-0 cursor-pointer items-center rounded-full border-0 bg-transparent p-[5px] shadow-[inset_0_0_0_1.5px_var(--muted)] transition-colors duration-[120ms] data-[state=checked]:bg-gold data-[state=checked]:shadow-none',
        // A finger needs more than the 36 by 22 that is drawn.
        '[@media(pointer:coarse)]:after:absolute [@media(pointer:coarse)]:after:-inset-3 [@media(pointer:coarse)]:after:content-[""]',
        'disabled:cursor-not-allowed disabled:opacity-50',
        className,
      )}
      {...props}
      {...waits}
    >
      <SwitchPrimitive.Thumb
        data-slot="switch-thumb"
        className="pointer-events-none block size-3.5 rounded-full bg-muted-foreground transition-transform duration-[120ms] data-[state=checked]:translate-x-4 data-[state=checked]:bg-on-gold"
      />
    </SwitchPrimitive.Root>
  )
}

export { Switch }
