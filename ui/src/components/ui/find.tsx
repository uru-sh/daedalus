import { SearchIcon } from 'lucide-react'
import { Icon } from '../../look/dots'
import { either, LOOK } from '../../look/on'
import { Input } from './input'

/** The field in a page's title line that narrows what the page lists. */
export function Find({
  label,
  value,
  onChange,
}: {
  label: string
  value: string
  onChange: (q: string) => void
}) {
  return (
    <span
      className={either(
        'relative w-52 @max-[52rem]/page:flex-1',
        'relative w-[220px] max-rail:w-auto max-rail:flex-1',
      )}
    >
      {LOOK ? (
        <span className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-muted-foreground">
          <Icon name="search" />
        </span>
      ) : (
        <SearchIcon
          aria-hidden="true"
          className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
        />
      )}
      <Input
        type="search"
        className={either(
          'h-8 rounded-full bg-raised pl-9 shadow-none max-rail:h-10',
          'h-9 pl-10 max-rail:h-11',
        )}
        placeholder={label}
        aria-label={label}
        value={value}
        onChange={(e) => onChange(e.target.value)}
      />
    </span>
  )
}
