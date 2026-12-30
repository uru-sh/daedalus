import { BoxIcon } from 'lucide-react'
import { useState } from 'react'
import { cn } from '../lib/cn'
import { pictureAt } from '../lib/folders'
import { idOf, Mark, whoseAt } from '../look/mark'
import { either } from '../look/on'

/**
 * A service's mark on its tile: white in both themes, because a mark is drawn for white. `full` is an
 * icon that is already a tile of its own (an app's), and fills it. A mark that does not come is a box.
 */
export const IconTile = either(Tile, ({ src, size = 32, className }: TileProps) => (
  <Mark id={idOf(src)} size={size} whose={whoseAt(src)} className={className ?? ''} />
))

type TileProps = { src: string; size?: number; full?: boolean; className?: string }

function Tile({ src, size = 32, full = false, className }: TileProps) {
  const [bad, setBad] = useState<string | null>(null)
  if (bad === src)
    return (
      <span
        className={cn(
          'grid flex-none place-items-center rounded-[23%] bg-raised text-foreground in-[.bg-raised]:bg-lifted',
          className,
        )}
        style={{ width: size, height: size }}
      >
        <BoxIcon size={size * 0.56} strokeWidth={1.75} aria-hidden="true" />
      </span>
    )
  return (
    <span
      className={cn(
        'relative block flex-none overflow-hidden rounded-[23%] bg-white after:absolute after:inset-0 after:rounded-[inherit] after:shadow-[inset_0_0_0_1px_var(--rim)] dark:brightness-90',
        className,
      )}
      style={{ width: size, height: size }}
    >
      <img
        src={pictureAt(src)}
        alt=""
        decoding="async"
        onError={() => setBad(src)}
        className={cn(
          'absolute [color-scheme:light]',
          full ? 'inset-0 size-full object-cover' : 'inset-[16%] size-[68%] object-contain',
        )}
      />
    </span>
  )
}
