import type { ReactNode } from 'react'
import { dots, NAME } from '../../../look/dots'
import { cn } from '../lib/cn'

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
const PICTURES = files(
  import.meta.glob<string>(
    ['../../../nix/{modules,providers}/**/*.dots.txt', '../../../look/icons/accounts/*.dots.txt'],
    {
      query: '?raw',
      import: 'default',
      eager: true,
    },
  ),
  (path) => (last(path) === 'icon' ? (path.split('/').at(-2) ?? '') : last(path)),
)

export type IconName =
  | 'activity'
  | 'alerts'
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
  | 'iphone'
  | 'android'
  | 'mac'
  | 'windows'
  | 'linux'
export type ComputerKind = 'laptop' | 'mini' | 'pc' | 'phone' | 'server' | 'tablet'

/** The same at 20 px, for the few that stand small beside a name. */
const SMALL = files(
  import.meta.glob<string>('../../../look/icons/accounts/small/*.dots.txt', {
    query: '?raw',
    import: 'default',
    eager: true,
  }),
  last,
)

export const hasPicture = (app: string): boolean => PICTURES.has(app)
export const hasSmall = (account: string): boolean => SMALL.has(account)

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

/** What stands in a computer or beside it, 32 px, 64 or 96: a disk that turns, one that does not, a router. */
export function PiecePicture({
  kind,
  size = 1,
}: {
  kind: 'disk' | 'stick' | 'router'
  size?: 1 | 2 | 3
}) {
  return <Dots text={ICONS.get(`part-${kind}`) ?? ''} size={size} className="text-foreground" />
}

/** What a system runs on, as far as its name says. */
export function kindOf(os: string): ComputerKind {
  const kinds: Record<string, ComputerKind> = {
    ios: 'phone',
    ipados: 'tablet',
    macos: 'laptop',
    watchos: 'phone',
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
  className,
}: {
  id: string
  name: string
  size?: 1 | 2 | 3
  className?: string
}): ReactNode {
  const text = PICTURES.get(id)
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

/** An account's small picture, 20 px. Ask `hasSmall` first. */
export const SmallPicture = ({ id }: { id: string }): ReactNode => (
  <Dots text={SMALL.get(id) ?? ''} className="text-foreground" />
)

/** The first letter or figure of a name, as a person writes it. */
export const firstOf = (name: string): string =>
  (/[\p{L}\p{N}]/u.exec(name)?.[0] ?? '?').toUpperCase()

/** The name of the program, 48 by 24. */
export const Name = () => <Dots text={NAME} size={2} />
