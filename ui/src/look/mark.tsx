import { cn } from '../lib/cn'
import { runs } from '../lib/marks'
import { ownPicture } from '../lib/own-pictures'
import { AppPicture, firstOf, hasPicture, hasSmall, SmallPicture, type Whose } from './dots'

// Where a page shows a service's mark, the new look shows our drawing of it, or the first letter of
// its name. Dots stand at 32 or 64 px, and from 20 the small one: any smaller place gets the letter.

/** The picture a module's app goes by: `tv` runs Jellyfin. */
export const pictureOf = (module: string): string => {
  if (ownPicture(module) !== undefined) return module
  const base = module.replace(/-(mcp|logs|pgvector)$/, '')
  return hasPicture(base) ? base : runs(base)
}

/** `/icons/jellyfin` and `/icon-jellyfin.svg` are both Jellyfin's; `/icon.svg` is this home's own. */
export const idOf = (src: string): string => {
  const file = (src.split('/').at(-1) ?? '').replace(/^icon-/, '').replace(/\.\w+$/, '')
  return file === 'icon' ? 'daedalus' : file
}

/** Whose it is, by where its picture is read: `/icons/` has the folders' apps, any other is a file of ours. */
export const whoseAt = (src: string): Whose | undefined =>
  /^\/?icons\//.test(src) ? undefined : 'ours'

/** An app's, or an outside account's: `github`, `gmail`, `openai`. The size is the place's, the dots keep theirs. */
export function Mark({
  id,
  name = id,
  size,
  whose,
  className,
}: {
  id: string
  name?: string
  size: number
  whose?: Whose | undefined
  className?: string
}) {
  // What we call another way (`tv` runs Jellyfin) is ours: the home's own app has its own name.
  const picture = whose === 'own' ? id : pictureOf(id)
  return (
    <span
      className={cn('grid flex-none place-items-center overflow-hidden', className)}
      style={{ width: size, height: size }}
    >
      {size >= 32 ? (
        <AppPicture id={picture} name={name} size={size >= 64 ? 2 : 1} whose={whose} />
      ) : size >= 20 && hasSmall(picture, whose) ? (
        <SmallPicture id={picture} whose={whose} />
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

/** By where its picture is read, so that an app of the home never stands for an account of that name. */
export const MarkAt = ({ src, ...p }: { src: string; name?: string; size: number }) => (
  <Mark id={idOf(src)} whose={whoseAt(src)} {...p} />
)

/** The same, where a page speaks of an outside account: an app of the home by that name is not it. */
export const AccountMark = (p: { id: string; name?: string; size: number; className?: string }) => (
  <Mark {...p} whose="ours" />
)
