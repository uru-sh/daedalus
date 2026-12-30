import { ChevronDownIcon, ChevronRightIcon } from 'lucide-react'
import { type ComponentProps, type ReactNode, useId } from 'react'
import { cn } from '../../lib/cn'
import { idOf, Mark } from '../../look/mark'
import { either, LOOK } from '../../look/on'
import { CONTROL, OPENS, OPTION, OVER, ROW } from '../../look/settings/parts'
import { IconTile } from '../icon-tile'
import { Input } from '../ui/input'
import { Dot, type DotState } from '../viz'

// What the pages of Settings are built from: a setting and its control, a row that opens a panel, a
// state and its word, a labelled field.

/** One setting: its name and a quiet line at the left, the control at the right. */
export function SettingRow({
  face,
  name,
  note,
  wide = false,
  place,
  children,
}: {
  /** In the new look, its picture, 32 px wide. */
  face?: ReactNode
  name: ReactNode
  note?: ReactNode
  /** The control is a field: on a phone it goes under its name and takes the width. */
  wide?: boolean
  place?: string
  children?: ReactNode
}) {
  return (
    <div
      data-place={place}
      className={cn(
        either(
          'flex min-h-16 items-center gap-x-6 gap-y-2.5 border-border border-t py-3 first:border-t-0',
          OPTION,
        ),
        LOOK && face !== undefined && 'relative max-rail:pl-[46px]',
        wide &&
          either(
            'max-rail:flex-col max-rail:items-stretch max-rail:py-4',
            'max-rail:flex-col max-rail:items-stretch',
          ),
      )}
    >
      {LOOK && face !== undefined && (
        <span className="-mr-3.5 max-[77.5rem]:-mr-1.5 max-rail:absolute max-rail:top-4 max-rail:left-0 max-rail:mr-0">
          {face}
        </span>
      )}
      <div className="min-w-0 flex-1">
        <div className={either('text-body font-semibold', 'font-medium text-ui')}>{name}</div>
        {note !== undefined && (
          <div
            className={cn(
              'text-pretty text-muted-foreground [overflow-wrap:anywhere]',
              either('mt-0.5 max-w-[34rem] text-ui', 'mt-[3px] max-w-[470px] text-note'),
            )}
          >
            {note}
          </div>
        )}
      </div>
      <div
        className={cn(
          'flex min-w-0 flex-none items-center justify-end gap-2',
          either('text-body', 'text-ui'),
          LOOK && (face !== undefined || wide) && 'max-rail:justify-start',
          wide &&
            either(
              'max-rail:justify-start [&_[data-slot=field]]:items-end max-rail:[&_*]:max-w-full max-rail:[&_[data-slot=field]]:items-stretch',
              CONTROL,
            ),
        )}
      >
        {children}
      </div>
    </div>
  )
}

/** A state in a word, beside its dot. */
export function StateWord({ state, children }: { state: DotState; children: string }) {
  if (LOOK)
    return (
      <span
        className={cn(
          'text-ui',
          state === 'ok' || state === 'off'
            ? 'text-muted-foreground'
            : state === 'bad'
              ? 'text-danger-ink'
              : 'text-foreground',
        )}
      >
        {children}
      </span>
    )
  return (
    <span className="inline-flex items-center gap-2 whitespace-nowrap text-ui text-foreground">
      <Dot state={state} />
      {children}
    </span>
  )
}

/** A row that opens its panel: a picture, a name, one line, and how it is. */
export const OpenRow = either(TileRow, DotsRow)

type OpenRowProps = {
  icon?: string
  /** In place of an icon: a person’s letter, a symbol. */
  face?: ReactNode
  name: ReactNode
  detail?: ReactNode
  state?: ReactNode
  /** In the new look, what to do about it, at the end of the row. */
  act?: ReactNode
  open: boolean
  place?: string
  onOpen: () => void
}

function DotsRow({ icon, face, name, detail, state, act, open, place, onOpen }: OpenRowProps) {
  return (
    <div
      data-place={place}
      className={cn(ROW, 'max-rail:flex-wrap max-rail:gap-y-0 max-rail:py-3.5')}
    >
      {icon === undefined ? face : <Mark id={idOf(icon)} size={32} />}
      <span className="min-w-0 flex-1">
        <button
          type="button"
          aria-expanded={open}
          onClick={onOpen}
          className={cn(OPENS, 'block max-w-full [overflow-wrap:anywhere]')}
        >
          {name}
        </button>
        {detail !== undefined && (
          <span className="block text-pretty text-muted-foreground [overflow-wrap:anywhere]">
            {detail}
          </span>
        )}
      </span>
      {(state !== undefined || act !== undefined) && (
        <span className="flex flex-none items-center gap-3.5 text-right text-muted-foreground max-rail:order-last max-rail:w-full max-rail:pt-3 max-rail:pb-0.5 max-rail:pl-[46px]">
          {state}
          {act !== undefined && <span className={OVER}>{act}</span>}
        </span>
      )}
      <ChevronRightIcon aria-hidden="true" className="size-4 flex-none text-faint" />
    </div>
  )
}

function TileRow({ icon, face, name, detail, state, open, place, onOpen }: OpenRowProps) {
  return (
    <button
      type="button"
      data-place={place}
      aria-expanded={open}
      onClick={onOpen}
      className={cn(
        'relative isolate flex min-h-[60px] w-full cursor-pointer items-center gap-3.5 border-0 border-border border-t bg-transparent py-2.5 text-left first:border-t-0',
        'before:-z-10 before:-inset-x-3 before:inset-y-0 before:absolute before:rounded-xl before:transition-colors before:duration-[120ms] hover:before:bg-raised active:before:bg-press',
        open && 'before:bg-selected hover:before:bg-selected',
      )}
    >
      {icon === undefined ? face : <IconTile src={icon} size={32} />}
      <span className="min-w-0 flex-1">
        <span className="block truncate text-body font-semibold text-foreground">{name}</span>
        {detail !== undefined && (
          <span className="block text-pretty text-ui text-muted-foreground [overflow-wrap:anywhere]">
            {detail}
          </span>
        )}
      </span>
      <span className="flex-none text-right text-ui text-muted-foreground">{state}</span>
      <ChevronRightIcon aria-hidden="true" className="size-4 flex-none text-faint" />
    </button>
  )
}

/** A person's letter, where there is no picture of them. */
export function Letter({ name, size = 32 }: { name: string; size?: number }) {
  return (
    <span
      aria-hidden="true"
      className={cn(
        'grid flex-none place-items-center rounded-full text-foreground',
        either('bg-foreground/10 font-semibold', 'bg-pick'),
      )}
      style={{ width: size, height: size, fontSize: Math.round(size * either(0.42, 0.4)) }}
    >
      {name.slice(0, 1).toUpperCase()}
    </span>
  )
}

/** A field under its label, the way every form of Settings and the sign-in pages have it. */
export function TextField({
  label,
  hint,
  value,
  onValue,
  className,
  ...input
}: Omit<ComponentProps<typeof Input>, 'value' | 'onChange' | 'id'> & {
  label: string
  hint?: ReactNode | undefined
  value: string
  onValue: (v: string) => void
}) {
  const id = useId()
  return (
    <div className={cn('flex flex-col text-left', either('gap-1.5', 'gap-[7px]'))}>
      <label htmlFor={id} className="text-ui font-semibold">
        {label}
      </label>
      <Input
        id={id}
        value={value}
        spellCheck={false}
        className={className}
        onChange={(e) => onValue(e.target.value)}
        {...input}
      />
      {hint !== undefined && <span className="text-note text-muted-foreground">{hint}</span>}
    </div>
  )
}

/** A link out, inside a sentence. */
export const Out = ({ href, children }: { href: string; children: ReactNode }) => (
  <a
    href={href}
    target="_blank"
    rel="noreferrer"
    className="text-foreground underline decoration-faint underline-offset-[3px]"
  >
    {children}
  </a>
)

/** More about it, for who wants it. */
export function More({ title, children }: { title: string; children: ReactNode }) {
  return (
    <details className="group">
      <summary className="inline-flex min-h-9 cursor-pointer list-none items-center gap-1.5 text-ui font-medium text-muted-foreground transition-colors duration-[120ms] hover:text-foreground max-rail:min-h-11 [&::-webkit-details-marker]:hidden">
        {title}
        <ChevronDownIcon
          aria-hidden="true"
          className="size-4 transition-transform duration-150 group-open:rotate-180"
        />
      </summary>
      <div className="fade-in flex animate-in flex-col gap-2.5 pt-1 pb-3 duration-150">
        {children}
      </div>
    </details>
  )
}
