import { cva, type VariantProps } from 'class-variance-authority'
import { Slot } from 'radix-ui'
import type { ComponentProps } from 'react'
import { useWaits } from '../../lib/client/waits'
import { cn } from '../../lib/cn'
import { either } from '../../look/on'

/**
 * Every button of the app. `default` is the one main action of a page, a
 * panel or a problem; everything beside it is `outline` (the plain fill).
 * `ghost` has no fill at rest, `destructive` is red words on the plain fill,
 * grey until it can be pressed.
 *
 * `sm` is for a row, `lg` for a page whose whole point is the button. An
 * icon alone (`icon`, `icon-sm`) is round and always has an `aria-label`.
 * On a phone the area that answers a finger is 44 high, whatever the size.
 */
const PLAIN = either(
  'bg-raised text-foreground in-[.bg-raised]:bg-lifted in-[.bg-raised]:hover:not-disabled:bg-press hover:not-disabled:bg-lifted active:not-disabled:bg-press aria-pressed:bg-lifted aria-expanded:bg-lifted',
  'bg-transparent text-foreground shadow-edge hover:not-disabled:bg-pick active:not-disabled:bg-line aria-pressed:bg-pick aria-expanded:bg-pick',
)

/** In the new look: gold is the one main action, everything beside it has one thin edge, and what
 *  removes something is ink, filled only where the last question is asked. */
const NEXT = {
  base: "relative inline-flex shrink-0 cursor-pointer select-none items-center justify-center gap-2 whitespace-nowrap rounded-lg border-0 text-ui font-medium no-underline transition-colors duration-[120ms] hover:no-underline disabled:cursor-default disabled:bg-transparent disabled:text-muted-foreground disabled:shadow-line [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
  default: 'bg-gold text-on-gold hover:not-disabled:bg-gold-over active:not-disabled:bg-gold-down',
  ghost:
    'bg-transparent text-muted-foreground disabled:shadow-none hover:not-disabled:bg-pick hover:not-disabled:text-foreground active:not-disabled:bg-line aria-expanded:bg-pick aria-expanded:text-foreground',
  destructive:
    'in-[[role=dialog]]:bg-foreground in-[[role=dialog]]:text-background in-[[role=dialog]]:shadow-none in-[[role=dialog]]:hover:not-disabled:bg-foreground in-[[role=dialog]]:hover:not-disabled:opacity-88',
  link: 'rounded-sm font-normal text-foreground underline decoration-edge underline-offset-4 disabled:shadow-none hover:underline hover:decoration-current',
  sm: 'h-[30px] px-3 text-note max-rail:h-11 max-rail:px-3.5 max-rail:text-ui',
  md: 'h-9 px-4 max-rail:h-11',
  lg: 'h-11 px-[22px] text-state',
  icon: 'size-9 max-rail:size-11',
  'icon-sm': 'size-[30px] max-rail:size-11',
}

const buttonVariants = cva(
  either(
    "relative inline-flex shrink-0 cursor-pointer select-none items-center justify-center gap-[7px] whitespace-nowrap rounded-full border-0 text-ui font-semibold no-underline transition-[background-color,opacity,scale] duration-[120ms] active:not-disabled:scale-[0.97] hover:no-underline disabled:cursor-not-allowed disabled:text-faint [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4 max-rail:after:absolute max-rail:after:inset-x-0 max-rail:after:inset-y-[calc((100%-44px)/2)] max-rail:after:content-['']",
    NEXT.base,
  ),
  {
    variants: {
      variant: {
        default: either(
          'bg-primary text-primary-foreground disabled:bg-raised hover:not-disabled:opacity-86 active:not-disabled:opacity-75',
          NEXT.default,
        ),
        outline: PLAIN,
        ghost: either(
          'bg-transparent text-muted-foreground hover:not-disabled:bg-raised hover:not-disabled:text-foreground active:not-disabled:bg-press aria-expanded:bg-raised aria-expanded:text-foreground',
          NEXT.ghost,
        ),
        destructive: cn(PLAIN, either('text-danger-ink', NEXT.destructive)),
        link: either(
          'active:not-disabled:scale-100 rounded-sm font-medium text-foreground underline decoration-faint underline-offset-[3px] hover:underline hover:decoration-current',
          NEXT.link,
        ),
      },
      size: {
        sm: either('h-7 px-3 text-note max-rail:h-8.5 max-rail:text-ui', NEXT.sm),
        default: either('h-9 px-4 max-rail:h-10', NEXT.md),
        lg: either('h-11 px-6', NEXT.lg),
        icon: either('size-9 max-rail:size-10', NEXT.icon),
        'icon-sm': either('size-7 max-rail:size-9', NEXT['icon-sm']),
      },
    },
    compoundVariants: [{ variant: 'link', className: 'h-auto p-0 max-rail:h-auto' }],
    defaultVariants: {
      variant: 'default',
      size: 'default',
    },
  },
)

function Button({
  className,
  variant,
  size,
  asChild = false,
  ...props
}: ComponentProps<'button'> & VariantProps<typeof buttonVariants> & { asChild?: boolean }) {
  const Comp = asChild ? Slot.Root : 'button'
  const waits = useWaits(props.disabled)
  return (
    <Comp
      data-slot="button"
      className={cn(buttonVariants({ variant, size, className }))}
      {...props}
      {...waits}
    />
  )
}

export { Button, buttonVariants }
