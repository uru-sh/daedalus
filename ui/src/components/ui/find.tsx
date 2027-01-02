import { Icon } from '../../look/dots'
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
    <span className="relative w-[220px] max-rail:flex-1">
      <Icon
        name="search"
        className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-muted-foreground"
      />
      <Input
        type="search"
        className={'h-9 pr-9 pl-10 [&::-webkit-search-cancel-button]:hidden'}
        placeholder={label}
        aria-label={label}
        value={value}
        onChange={(e) => onChange(e.target.value)}
      />
      {value !== '' && (
        <button
          type="button"
          aria-label="Clear"
          className="absolute top-0 right-0 grid h-full w-9 cursor-pointer place-items-center rounded-lg border-0 bg-transparent p-0 text-muted-foreground hover:text-foreground max-rail:w-11"
          onClick={(e) => {
            onChange('')
            e.currentTarget.parentElement?.querySelector('input')?.focus()
          }}
        >
          <Icon name="close" />
        </button>
      )}
    </span>
  )
}
