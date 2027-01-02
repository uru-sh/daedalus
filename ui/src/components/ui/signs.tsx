import {
  ArrowRight as ArrowRightLine,
  ArrowUpRight as ArrowUpRightLine,
  Check as CheckLine,
  Copy as CopyLine,
  Ellipsis as EllipsisLine,
  Eye as EyeLine,
  EyeOff as EyeOffLine,
  Lock as LockLine,
  type LucideIcon,
  Pencil as PencilLine,
  Plus as PlusLine,
  Trash2 as Trash2Line,
  Undo2 as Undo2Line,
  X as XLine,
} from 'lucide-react'
import { dots } from '../../../../look/dots'
import { cn } from '../../lib/cn'
import { Icon, type IconName } from '../../look/dots'
import { LOOK } from '../../look/on'

// The small signs in and beside a button: in lines, or in dots where the new look is on.

type Props = {
  className?: string
  strokeWidth?: number
  'aria-label'?: string
  'aria-hidden'?: 'true'
}

const sign =
  (Line: LucideIcon, name: IconName) =>
  ({ className, ...more }: Props) =>
    LOOK ? (
      <Icon name={name} className={cn(className, 'size-5')} />
    ) : (
      <Line {...more} {...(className === undefined ? {} : { className })} />
    )

const OUT = dots(
  '..#######\n........#\n.......##\n......#.#\n.....#..#\n....#...#\n...#....#\n..#......\n.#.......',
).path
const TO = dots(
  '.........\n.....#...\n......#..\n.......#.\n#########\n.......#.\n......#..\n.....#...\n.........',
).path

/** Nine dots, so that it stands in a line of words. */
const small =
  (Line: LucideIcon, path: string) =>
  ({ className, ...more }: Props) =>
    LOOK ? (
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
    ) : (
      <Line {...more} {...(className === undefined ? {} : { className })} />
    )

export const ArrowRight = small(ArrowRightLine, TO)
export const ArrowUpRight = small(ArrowUpRightLine, OUT)
export const Check = sign(CheckLine, 'check')
export const Copy = sign(CopyLine, 'copy')
export const Ellipsis = sign(EllipsisLine, 'more')
export const Eye = sign(EyeLine, 'eye')
export const EyeOff = sign(EyeOffLine, 'eye-off')
export const Lock = sign(LockLine, 'lock')
export const Pencil = sign(PencilLine, 'pencil')
export const Plus = sign(PlusLine, 'plus')
export const Trash2 = sign(Trash2Line, 'trash')
export const Undo2 = sign(Undo2Line, 'undo')
export const X = sign(XLine, 'close')
