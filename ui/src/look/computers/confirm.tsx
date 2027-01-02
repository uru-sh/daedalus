import type { ReactNode } from 'react'
import type { ArmedConfirm } from '../../components/armed-confirm'
import { Ask } from '../ask'

/** How long a question stays: until it is answered, for as long as a day. */
export const UNTIL_ANSWERED = 86_400_000

type Props = Omit<Parameters<typeof ArmedConfirm>[0], 'confirm'> & {
  /** The dialog's question, with the name of the thing in it. */
  title: string
  confirm: string
}

/** What a press costs, before it is done, in a dialog. */
export const Confirm = ({
  title,
  cost,
  confirm,
  onConfirm,
  onCancel,
  variant,
  children,
}: Props) => (
  <Ask
    open
    title={title}
    act={confirm}
    mild={variant === 'default'}
    onAct={onConfirm}
    onClose={onCancel}
  >
    {cost as ReactNode}
    {children !== undefined && <div className="mt-4">{children}</div>}
  </Ask>
)
