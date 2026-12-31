import type { ReactNode } from 'react'
import { dots, NAME } from '../../../look/dots'
import { cn } from '../lib/cn'
import { ownPicture } from '../lib/own-pictures'

// Pictures in dots (look/AGENTS.md): the menu's, the computers', and one for each app and outside
// account that has its own. They are ink in the colour of the words around them, one dot is 1 or 2 px and
// never a part of one. No list names them: a picture is found by its file.

const files = (all: Record<string, string>, nameOf: (path: string) => string) =>
  new Map(Object.entries(all).map(([path, text]) => [nameOf(path), text]))
const last = (path: string) => path.split('/').at(-1)?.split('.')[0] ?? ''

const ICONS = files(
  import.meta.glob<string>('../../../look/icons/*.txt', {
    query: '?raw',
    import: 'default',
    eager: true,
  }),
  last,
)
/** By the folder's name, or by the file's own where it is not `icon`. */
const appOf = (path: string) =>
  last(path) === 'icon' ? (path.split('/').at(-2) ?? '') : last(path)
const BIG = files(
  import.meta.glob<string>(
    [
      '../../../nix/{modules,providers}/**/*.dots.txt',
      '../../../look/icons/accounts/*.dots.txt',
      // Written out from here: `!**/` would begin at ui/ and leave the small ones in.
      '!../../../{nix,look}/**/*.small.dots.txt',
    ],
    { query: '?raw', import: 'default', eager: true },
  ),
  appOf,
)
/** The same thing drawn for 20 px, beside the large one. */
const SMALL = files(
  import.meta.glob<string>(
    [
      '../../../nix/{modules,providers}/**/*.small.dots.txt',
      '../../../look/icons/accounts/*.small.dots.txt',
    ],
    { query: '?raw', import: 'default', eager: true },
  ),
  appOf,
)

export type IconName =
  | 'activity'
  | 'alerts'
  | 'build'
  | 'check'
  | 'close'
  | 'computers'
  | 'database'
  | 'door'
  | 'files'
  | 'grid'
  | 'home'
  | 'key'
  | 'lock'
  | 'logs'
  | 'mail'
  | 'more'
  | 'net'
  | 'out'
  | 'search'
  | 'settings'
  | 'updates'
  | 'waiting'
  | 'watch'
  | 'iphone'
  | 'android'
  | 'mac'
  | 'windows'
  | 'linux'
export type ComputerKind = 'laptop' | 'mini' | 'pc' | 'phone' | 'server' | 'tablet' | 'watch'

/**
 * Whose picture a name asks for. `own`: an app this home made, which never wears one of ours. `ours`: a
 * program or an account we drew. Neither said: the home's own by that name, or else ours.
 */
export type Whose = 'own' | 'ours'

function textOf(id: string, size: 'big' | 'small', whose?: Whose): string | undefined {
  const own = whose === 'ours' ? undefined : ownPicture(id)
  if (own !== undefined || whose === 'own') return own?.[size]
  return (size === 'big' ? BIG : SMALL).get(id)
}

export const hasPicture = (app: string, whose?: Whose): boolean =>
  textOf(app, 'big', whose) !== undefined
export const hasSmall = (app: string, whose?: Whose): boolean =>
  textOf(app, 'small', whose) !== undefined

/** Ink on nothing. A word always stands beside it, so a reader that cannot see it skips it. */
function Dots({
  text,
  size = 1,
  className,
}: {
  text: string
  size?: 1 | 2 | 3
  className?: string
}) {
  const { path, w, h } = dots(text)
  return (
    <svg
      width={w * size}
      height={h * size}
      viewBox={`0 0 ${String(w)} ${String(h)}`}
      shapeRendering="crispEdges"
      fill="currentColor"
      aria-hidden="true"
      className={cn('block flex-none', className)}
    >
      <path d={path} />
    </svg>
  )
}

/** One of the menu, 20 px. */
export function Icon({ name, className }: { name: IconName; className?: string }) {
  return <Dots text={ICONS.get(name) ?? ''} {...(className === undefined ? {} : { className })} />
}

/** A computer as the machine it is, 32 px, 64 or 96. */
export function ComputerPicture({ kind, size = 1 }: { kind: ComputerKind; size?: 1 | 2 | 3 }) {
  return <Dots text={ICONS.get(`computer-${kind}`) ?? ''} size={size} className="text-foreground" />
}

/** What stands in a computer or beside it. The two chips are on the board, as in a phone. */
export type PieceKind =
  | 'board'
  | 'case'
  | 'cooler'
  | 'cpu'
  | 'disk'
  | 'disk-chip'
  | 'gpu'
  | 'memory'
  | 'memory-chip'
  | 'network'
  | 'psu'
  | 'router'
  | 'stick'

/** One of them, 32 px, 64 or 96. */
export function PiecePicture({ kind, size = 1 }: { kind: PieceKind; size?: 1 | 2 | 3 }) {
  return <Dots text={ICONS.get(`part-${kind}`) ?? ''} size={size} className="text-foreground" />
}

/** What something here is built on, 32 px. */
export const BasePicture = () => (
  <Dots text={ICONS.get('made-base') ?? ''} className="text-foreground" />
)

/** What a system runs on, as far as its name says. */
export function kindOf(os: string): ComputerKind {
  const kinds: Record<string, ComputerKind> = {
    ios: 'phone',
    ipados: 'tablet',
    macos: 'laptop',
    watchos: 'watch',
    linux: 'pc',
    windows: 'pc',
  }
  return kinds[os] ?? 'pc'
}

/**
 * An app, 32 px, 64 or 96: its picture, or the first letter of its name where nobody drew one. Never a
 * project's logo.
 */
export function AppPicture({
  id,
  name,
  size = 1,
  whose,
  className,
}: {
  id: string
  name: string
  size?: 1 | 2 | 3
  whose?: Whose | undefined
  className?: string
}): ReactNode {
  const text = textOf(id, 'big', whose)
  if (text !== undefined)
    return <Dots text={text} size={size} className={cn('text-foreground', className)} />
  return (
    <span
      aria-hidden="true"
      className={cn(
        'grid flex-none place-items-center font-light text-foreground tracking-[-0.04em]',
        size === 1
          ? 'size-8 text-[28px] leading-8'
          : size === 2
            ? 'size-16 text-[56px] leading-[64px]'
            : 'size-24 text-[84px] leading-[96px]',
        className,
      )}
    >
      {firstOf(name)}
    </span>
  )
}

/** The small one, 20 px. Ask `hasSmall` first. */
export const SmallPicture = ({
  id,
  whose,
}: {
  id: string
  whose?: Whose | undefined
}): ReactNode => <Dots text={textOf(id, 'small', whose) ?? ''} className="text-foreground" />

/** The first letter or figure of a name, as a person writes it. */
export const firstOf = (name: string): string =>
  (/[\p{L}\p{N}]/u.exec(name)?.[0] ?? '?').toUpperCase()

/** The name of the program, 48 by 24. */
export const Name = () => <Dots text={NAME} size={2} />
