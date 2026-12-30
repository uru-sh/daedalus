import { Dialog } from 'radix-ui'
import { type ReactNode, useRef } from 'react'
import { DIALOG_OVERLAY, DIALOG_PANEL } from '../components/tokens'
import { Button } from '../components/ui/button'

/** The foot of a dialog: at the right, and on a phone under each other with the act first. */
export const DIALOG_FOOT =
  'mt-[26px] flex justify-end gap-2.5 max-rail:flex-col-reverse max-rail:[&>*]:h-12 max-rail:[&>*]:text-state'

/** One question before something stops or goes. The keyboard starts on the answer that changes nothing. */
export function Ask({
  open,
  title,
  children,
  act,
  keep = 'Cancel',
  mild = false,
  onAct,
  onClose,
}: {
  open: boolean
  title: string
  /** What it costs, and what stays. */
  children?: ReactNode
  /** The verb: "Remove". */
  act: string
  keep?: string
  /** Nothing is lost by it: an update, not a removal. */
  mild?: boolean
  onAct: () => void
  onClose: () => void
}) {
  const safe = useRef<HTMLButtonElement>(null)
  const from = useRef<Element | null>(null)
  return (
    <Dialog.Root open={open} onOpenChange={(o) => !o && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className={DIALOG_OVERLAY} />
        <Dialog.Content
          className={DIALOG_PANEL}
          {...(children === undefined ? { 'aria-describedby': undefined } : {})}
          onOpenAutoFocus={(e) => {
            from.current = document.activeElement
            e.preventDefault()
            safe.current?.focus()
          }}
          onCloseAutoFocus={(e) => {
            // It has no trigger of its own to go back to.
            e.preventDefault()
            if (from.current instanceof HTMLElement) from.current.focus()
          }}
        >
          <Dialog.Title className="m-0 font-medium text-[20px] leading-[26px] tracking-[-0.015em]">
            {title}
          </Dialog.Title>
          {children !== undefined && (
            <Dialog.Description asChild>
              <div className="mt-2 text-body text-muted-foreground">{children}</div>
            </Dialog.Description>
          )}
          <div className={DIALOG_FOOT}>
            <Button ref={safe} variant="outline" onClick={onClose}>
              {keep}
            </Button>
            <Button variant={mild ? 'default' : 'destructive'} onClick={onAct}>
              {act}
            </Button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  )
}
