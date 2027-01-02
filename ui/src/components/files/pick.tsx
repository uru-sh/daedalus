import { useId } from 'react'
import type { AppLibrary, AppsDisk } from '../../host/controller/generated'
import { cn } from '../../lib/cn'
import { bytes } from '../../lib/format'
import { asksWhere, diskName, type Picked } from './words'

const ROUND =
  'mt-[3px] size-4 flex-none rounded-full shadow-[inset_0_0_0_1px_var(--input)] transition-shadow duration-100'

/** The one question of an app that people bring files to, where there is more than one disk. One
 * that cannot be used stays in the list with its reason. */
export function WhereFilesGo({
  brings,
  disks,
  libraries,
  on: computer,
  picked,
  onPick,
  disabled = false,
}: {
  brings: readonly string[]
  disks: readonly AppsDisk[] | null
  /** What people brought to this app there before. */
  libraries: readonly AppLibrary[]
  /** The computer's name, where it is not this one. */
  on?: string
  picked: Picked
  onPick: (disk: Picked) => void
  disabled?: boolean
}) {
  const name = useId()
  if (disks === null || !asksWhere(brings, disks, libraries)) return null
  return (
    <fieldset className="m-0 min-w-0 border-0 p-0 py-2.5" disabled={disabled} data-where-files-go>
      <legend className="float-left mb-1 w-full p-0 font-medium text-ui">Where the files go</legend>
      <div className="clear-both">
        {disks.map((d) => {
          const on = d.id === picked
          const under = d.why ?? d.says
          return (
            <label
              key={d.id ?? ''}
              className={cn(
                'group flex min-h-10 items-start gap-3 border-border border-b py-2 text-ui last:border-b-0 max-rail:min-h-11 max-rail:py-2.5',
                'has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-primary-dim',
                d.why === null ? 'cursor-pointer' : 'cursor-default text-muted-foreground',
              )}
            >
              <input
                type="radio"
                className="sr-only"
                name={name}
                checked={on}
                disabled={d.why !== null}
                aria-describedby={under === null ? undefined : `${name}-${d.id ?? ''}`}
                onChange={() => onPick(d.id)}
              />
              <span
                aria-hidden="true"
                className={cn(
                  ROUND,
                  on && 'shadow-[inset_0_0_0_5px_var(--foreground)]',
                  !on && d.why === null && 'group-hover:shadow-[inset_0_0_0_1px_var(--foreground)]',
                  d.why !== null && 'opacity-40',
                )}
              />
              <span className="min-w-0 flex-1">
                <span className="flex items-baseline justify-between gap-4">
                  <span className="min-w-0 wrap-anywhere">{diskName(d, computer)}</span>
                  <span className="flex-none text-muted-foreground tabular-nums">
                    {bytes(d.free)} free
                  </span>
                </span>
                {under !== null && (
                  <span
                    id={`${name}-${d.id ?? ''}`}
                    className={cn(
                      'block max-w-[64ch] text-pretty text-note wrap-anywhere',
                      d.why === null && 'text-foreground',
                    )}
                  >
                    {under}
                  </span>
                )}
              </span>
            </label>
          )
        })}
      </div>
    </fieldset>
  )
}
