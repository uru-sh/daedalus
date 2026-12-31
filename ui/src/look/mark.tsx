import { cn } from '../lib/cn'
import { runs } from '../lib/marks'
import { AppPicture, firstOf, hasPicture, hasSmall, SmallPicture } from './dots'

// Where a page shows a service's mark, the new look shows our drawing of it, or the first letter of
// its name. Dots stand at 32 or 64 px, and at 20 for the few drawn small: any other place gets the letter.

/** The picture a module's app goes by: `tv` runs Jellyfin. */
export const pictureOf = (module: string): string => {
  const base = module.replace(/-(mcp|logs|pgvector)$/, '')
  return hasPicture(base) ? base : runs(base)
}

/** `/icons/jellyfin` and `/icon-jellyfin.svg` are both Jellyfin's; `/icon.svg` is this home's own. */
export const idOf = (src: string): string => {
  const file = (src.split('/').at(-1) ?? '').replace(/^icon-/, '').replace(/\.\w+$/, '')
  return file === 'icon' ? 'daedalus' : file
}

/** An app's, or an outside account's: `github`, `gmail`, `openai`. The size is the place's, the dots keep theirs. */
export function Mark({
  id,
  name = id,
  size,
  className,
}: {
  id: string
  name?: string
  size: number
  className?: string
}) {
  return (
    <span
      className={cn('grid flex-none place-items-center overflow-hidden', className)}
      style={{ width: size, height: size }}
    >
      {size >= 32 ? (
        <AppPicture id={pictureOf(id)} name={name} size={size >= 64 ? 2 : 1} />
      ) : size >= 20 && hasSmall(pictureOf(id)) ? (
        <SmallPicture id={pictureOf(id)} />
      ) : (
        <span
          aria-hidden="true"
          className="font-light text-foreground"
          style={{ fontSize: size * 0.88, lineHeight: 1 }}
        >
          {firstOf(name)}
        </span>
      )}
    </span>
  )
}

/** The same, where a page speaks of an outside account and not of an app. */
export const AccountMark = Mark
