import type { ReactNode } from 'react'
import { ARM_MS, ArmedConfirm } from '../../components/armed-confirm'
import { Ask } from '../ask'
import { either } from '../on'

/** How long a question stays: in a dialog until it is answered, for as long as a day. */
export const armedFor = (ms: number = ARM_MS) => either(ms, 86_400_000)

type Props = Omit<Parameters<typeof ArmedConfirm>[0], 'confirm'> & {
  /** The dialog's question, with the name of the thing in it. */
  title: string
  confirm: string
}

/** What a press costs, before it is done: under the button before, in a dialog in the new look. */
export const Confirm = either(
  ({ title: _, ...rest }: Props) => <ArmedConfirm {...rest} />,
  ({ title, cost, confirm, onConfirm, onCancel, variant, children }: Props) => (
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
  ),
)
