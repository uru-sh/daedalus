import { type ReactNode, useState } from 'react'
import { Button, type buttonVariants } from '../components/ui/button'
import { Ask } from './ask'

type Look = NonNullable<Parameters<typeof buttonVariants>[0]>

/** A button that asks in a dialog before it does it. */
export function AskButton({
  label,
  working,
  ask,
  busy = false,
  disabled = false,
  onSure,
  variant = 'ghost',
  size = 'sm',
  className,
  title,
  children,
}: {
  /** The verb, on both presses. */
  label: string
  /** The verb while it is done: "Removing". */
  working: string
  /** What it costs, where the row does not say it. */
  ask?: ReactNode
  busy?: boolean
  disabled?: boolean
  onSure: () => void
  variant?: Look['variant']
  size?: Look['size']
  className?: string
  title?: string
  /** The buttons beside it. */
  children?: ReactNode
}) {
  const [open, setOpen] = useState(false)
  return (
    <>
      {children}
      <Button
        type="button"
        variant={variant}
        size={size}
        className={className}
        title={title}
        disabled={busy || disabled}
        onClick={() => setOpen(true)}
      >
        {busy ? working : label}
      </Button>
      <Ask
        open={open}
        title={`${label}?`}
        act={label}
        onAct={() => {
          setOpen(false)
          onSure()
        }}
        onClose={() => setOpen(false)}
      >
        {ask}
      </Ask>
    </>
  )
}
