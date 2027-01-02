import { dots } from '../../../../look/dots'
import { cn } from '../../lib/cn'
import { Icon, type IconName } from '../../look/dots'

// The small signs in and beside a button: in dots.

type Props = {
  className?: string
  strokeWidth?: number
  'aria-label'?: string
  'aria-hidden'?: 'true'
}

const sign =
  (name: IconName) =>
  ({ className }: Props) => <Icon name={name} className={cn(className, 'size-5')} />

const OUT = dots(
  '..#######\n........#\n.......##\n......#.#\n.....#..#\n....#...#\n...#....#\n..#......\n.#.......',
).path
const TO = dots(
  '.........\n.....#...\n......#..\n.......#.\n#########\n.......#.\n......#..\n.....#...\n.........',
).path

/** Nine dots, so that it stands in a line of words. */
const small =
  (path: string) =>
  ({ className, ...more }: Props) => (
    <>
      <svg
        viewBox="0 0 9 9"
        shapeRendering="crispEdges"
        fill="currentColor"
        className={cn(className, 'inline size-[9px] flex-none align-baseline')}
        aria-hidden="true"
      >
        <path d={path} />
      </svg>
      {more['aria-label'] !== undefined && <span className="sr-only">{more['aria-label']}</span>}
    </>
  )

export const ArrowRight = small(TO)
export const ArrowUpRight = small(OUT)
export const Check = sign('check')
export const Copy = sign('copy')
export const Ellipsis = sign('more')
export const Eye = sign('eye')
export const EyeOff = sign('eye-off')
export const Lock = sign('lock')
export const Pencil = sign('pencil')
export const Plus = sign('plus')
export const Trash2 = sign('trash')
export const Undo2 = sign('undo')
export const X = sign('close')
