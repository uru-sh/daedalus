import type { ComponentProps } from 'react'
import { cn } from '../../lib/cn'
import { either } from '../../look/on'

function Skeleton({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="skeleton"
      className={cn(either('rounded-md bg-raised', '[background:var(--open)]'), className)}
      {...props}
    />
  )
}

export { Skeleton }
