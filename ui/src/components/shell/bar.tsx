import { cn } from '../../lib/cn'

// The left bar. The four places never move; what the page is inside of stands under them, with its
// items. Folded, it is a column of the same icons and each says its name under the pointer.

/** One line of the bar. */
export const NAV = cn(
  'relative mb-px flex h-8 w-full flex-none cursor-pointer items-center gap-2.5 rounded-md border-0 bg-transparent px-2.5 text-left',
  'select-none text-ui font-medium text-muted-foreground no-underline outline-offset-[-2px] transition-colors duration-[120ms] hover:no-underline',
  'hover:bg-bar-hover hover:text-foreground active:bg-press',
  '[&>svg]:size-4 [&>svg]:flex-none',
  'nav-collapsed:h-9 nav-collapsed:w-10 nav-collapsed:justify-center nav-collapsed:px-0 nav-collapsed:[&>svg]:size-[18px]',
)
