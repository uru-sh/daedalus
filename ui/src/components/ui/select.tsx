import { CheckIcon, ChevronsUpDownIcon } from 'lucide-react'
import { Select as SelectPrimitive } from 'radix-ui'
import type { ComponentProps } from 'react'
import { cn } from '../../lib/cn'
import { either } from '../../look/on'
import { MENU_ITEM, MENU_OPENS } from './dropdown-menu'
import { FIELD } from './input'

function Select({ ...props }: ComponentProps<typeof SelectPrimitive.Root>) {
  return <SelectPrimitive.Root data-slot="select" {...props} />
}

function SelectGroup({ ...props }: ComponentProps<typeof SelectPrimitive.Group>) {
  return <SelectPrimitive.Group data-slot="select-group" {...props} />
}

function SelectValue({ ...props }: ComponentProps<typeof SelectPrimitive.Value>) {
  return <SelectPrimitive.Value data-slot="select-value" {...props} />
}

/** In a form it is a field like the others; over a list it is a chip; inside a line it is words. */
export type SelectLook = 'field' | 'chip' | 'words'

const LOOK: Record<SelectLook, string> = {
  field: cn(
    FIELD,
    either('h-9 pr-2.5 pl-3 max-rail:h-11', 'h-[38px] pr-2.5 pl-3 max-rail:h-11'),
    'hover:not-disabled:bg-raised data-[state=open]:shadow-[inset_0_0_0_2px_var(--ring)]',
  ),
  chip: either(
    'h-8 w-fit rounded-full border-0 bg-raised pr-2.5 pl-3.5 text-ui font-semibold hover:not-disabled:bg-lifted data-[state=open]:bg-lifted max-rail:h-9',
    'h-9 w-fit rounded-lg border-0 bg-transparent pr-2.5 pl-3 text-ui font-medium shadow-edge hover:not-disabled:bg-pick data-[state=open]:bg-pick max-rail:h-11',
  ),
  words: either(
    'h-8 w-fit rounded-full border-0 bg-transparent px-2.5 text-ui font-medium text-muted-foreground hover:not-disabled:bg-raised hover:not-disabled:text-foreground data-[state=open]:bg-raised data-[state=open]:text-foreground max-rail:h-9',
    'h-8 w-fit rounded-lg border-0 bg-transparent px-2.5 text-ui font-normal text-muted-foreground hover:not-disabled:text-foreground data-[state=open]:text-foreground max-rail:h-11',
  ),
}

function SelectTrigger({
  className,
  look = 'field',
  children,
  ...props
}: ComponentProps<typeof SelectPrimitive.Trigger> & { look?: SelectLook }) {
  return (
    <SelectPrimitive.Trigger
      data-slot="select-trigger"
      className={cn(
        'relative inline-flex min-w-0 cursor-pointer items-center justify-between gap-2 whitespace-nowrap text-left transition-[background-color,box-shadow,color] duration-[120ms]',
        LOOK[look],
        "max-rail:after:absolute max-rail:after:inset-x-0 max-rail:after:inset-y-[calc((100%-44px)/2)] max-rail:after:content-['']",
        '*:data-[slot=select-value]:min-w-0 *:data-[slot=select-value]:truncate',
        'data-[placeholder]:text-muted-foreground',
        either(
          'disabled:cursor-not-allowed disabled:opacity-50',
          'disabled:cursor-not-allowed disabled:text-muted-foreground',
        ),
        className,
      )}
      {...props}
    >
      {children}
      <SelectPrimitive.Icon asChild>
        <ChevronsUpDownIcon className="size-3.5 flex-none text-muted-foreground" />
      </SelectPrimitive.Icon>
    </SelectPrimitive.Trigger>
  )
}

function SelectContent({
  className,
  children,
  ...props
}: ComponentProps<typeof SelectPrimitive.Content>) {
  return (
    <SelectPrimitive.Portal>
      <SelectPrimitive.Content
        data-slot="select-content"
        position="popper"
        sideOffset={6}
        collisionPadding={8}
        className={cn(
          'relative z-[80] max-h-(--radix-select-content-available-height) min-w-(--radix-select-trigger-width) max-w-(--radix-select-content-available-width) origin-(--radix-select-content-transform-origin) overflow-hidden rounded-xl bg-popover text-foreground shadow-float',
          either('', 'rounded-2xl'),
          MENU_OPENS,
          className,
        )}
        {...props}
      >
        {/* Radix hides this bar for two arrows; every other list of the app has the bar. */}
        <SelectPrimitive.Viewport className="scroll-my-[5px] p-[5px] [scrollbar-width:thin]!">
          {children}
        </SelectPrimitive.Viewport>
      </SelectPrimitive.Content>
    </SelectPrimitive.Portal>
  )
}

function SelectLabel({ className, ...props }: ComponentProps<typeof SelectPrimitive.Label>) {
  return (
    <SelectPrimitive.Label
      data-slot="select-label"
      className={cn('px-2.5 pt-2.5 pb-1 text-note text-muted-foreground', className)}
      {...props}
    />
  )
}

function SelectItem({
  className,
  children,
  ...props
}: ComponentProps<typeof SelectPrimitive.Item>) {
  return (
    <SelectPrimitive.Item
      data-slot="select-item"
      className={cn(MENU_ITEM, 'w-full scroll-my-9 pr-9 max-rail:min-h-11', className)}
      {...props}
    >
      <SelectPrimitive.ItemText>{children}</SelectPrimitive.ItemText>
      <span className="absolute right-2.5 flex size-4 items-center justify-center">
        <SelectPrimitive.ItemIndicator>
          <CheckIcon />
        </SelectPrimitive.ItemIndicator>
      </span>
    </SelectPrimitive.Item>
  )
}

export { Select, SelectContent, SelectGroup, SelectItem, SelectLabel, SelectTrigger, SelectValue }
