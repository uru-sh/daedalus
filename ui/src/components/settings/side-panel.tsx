import { Dialog } from 'radix-ui'
import { type ReactNode, useEffect, useRef, useState } from 'react'
import { cn } from '../../lib/cn'
import { DIALOG_FOOT } from '../../look/ask'
import { Values } from '../../look/settings/parts'
import { DIALOG_OVERLAY, DIALOG_PANEL } from '../tokens'
import { Button } from '../ui/button'
import { useBackTo } from '../use-armed'

// What is inside a panel of Settings, and the question a button asks before it does something, in the middle of the page.

/** Shut at once, gone once it has left the screen: only then is `onClose` told. */
function useLeaving(onClose: () => void) {
  const [open, setOpen] = useState(true)
  const close = useRef(onClose)
  close.current = onClose
  useEffect(() => {
    if (open) return
    const t = setTimeout(() => close.current(), 120)
    return () => clearTimeout(t)
  }, [open])
  return { open, onOpenChange: setOpen }
}

/** What is on its way out, for every layer of a panel or a question. */
const LEAVES =
  'data-[state=closed]:fade-out data-[state=closed]:animate-out data-[state=closed]:fill-mode-forwards data-[state=closed]:duration-[120ms]'

/** A group inside a panel. */
export function PanelPart({
  title,
  place,
  children,
}: {
  title?: string
  place?: string
  children: ReactNode
}) {
  return (
    <section data-place={place} className="mt-3">
      {title !== undefined && <h3 className="m-0 mb-3 text-section">{title}</h3>}
      <div>{children}</div>
    </section>
  )
}

/** Name left, value right. A long value goes under its name. */
export function PanelFacts({ rows }: { rows: { k: string; v: ReactNode }[] }) {
  return <Values rows={rows} />
}

/** A question in the middle of the page, over the panel that asks it too: a form, or what a red button costs. */
export function AskDialog({
  title,
  detail,
  stays = false,
  onClose,
  children,
}: {
  title: string
  detail?: ReactNode
  /** What it shows is not shown again: Escape and a press beside it do not close it. */
  stays?: boolean
  onClose: () => void
  children: ReactNode
}) {
  const leaving = useLeaving(onClose)
  const backTo = useBackTo()
  const hold = stays ? (e: Event) => e.preventDefault() : undefined
  return (
    <Dialog.Root {...leaving}>
      <Dialog.Portal>
        <Dialog.Overlay className={cn(DIALOG_OVERLAY, 'z-[74]', LEAVES)} />
        <Dialog.Content
          onCloseAutoFocus={backTo}
          {...(detail === undefined ? { 'aria-describedby': undefined } : {})}
          {...(hold === undefined ? {} : { onEscapeKeyDown: hold, onInteractOutside: hold })}
          className={cn(cn(DIALOG_PANEL, 'z-[75]'), LEAVES)}
        >
          <Dialog.Title className="m-0 font-medium text-[20px] leading-[26px] tracking-[-0.015em]">
            {title}
          </Dialog.Title>
          {detail !== undefined && (
            <Dialog.Description asChild>
              <div className="text-body text-muted-foreground mt-2">{detail}</div>
            </Dialog.Description>
          )}
          <div className={'mt-5 flex flex-col gap-5 [&_form]:gap-5'}>{children}</div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  )
}

/** The way out of a question. */
export const DialogCancel = () => (
  <Dialog.Close asChild>
    <Button type="button" variant="outline">
      Cancel
    </Button>
  </Dialog.Close>
)

/** The end of a dialog: the way out, then what it does. */
export function DialogFoot({ children }: { children: ReactNode }) {
  return <div className={cn(DIALOG_FOOT, 'mt-1.5')}>{children}</div>
}
