import { type ReactNode, useState } from 'react'
import { Button, type buttonVariants } from '../components/ui/button'
import { Ask } from './ask'

type Look = NonNullable<Parameters<typeof buttonVariants>[0]>

/** A button that asks in a dialog before it does it (components/sure-button.tsx says of each prop). */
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
  label: string
  working: string
  ask?: ReactNode
  busy?: boolean
  disabled?: boolean
  onSure: () => void
  variant?: Look['variant']
  size?: Look['size']
  className?: string
  title?: string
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
