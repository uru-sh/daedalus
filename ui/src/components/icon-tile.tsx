import { idOf, Mark, whoseAt } from '../look/mark'

/**
 * A service's mark on its tile: white in both themes, because a mark is drawn for white. `full` is an
 * icon that is already a tile of its own (an app's), and fills it. A mark that does not come is a box.
 */
export const IconTile = ({ src, size = 32, className }: TileProps) => (
  <Mark id={idOf(src)} size={size} whose={whoseAt(src)} className={className ?? ''} />
)

type TileProps = { src: string; size?: number; full?: boolean; className?: string }
