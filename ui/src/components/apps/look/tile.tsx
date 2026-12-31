import { Link, type NavigateOptions } from '@tanstack/react-router'
import { type ReactNode, useState } from 'react'
import type { Says } from '../../../lib/app-groups'
import { cn } from '../../../lib/cn'
import { ArrowUpRight as ArrowUpRightIcon } from '../../ui/signs'

// One app on the Apps page, as a tile, as what it looks like, or as a line of a list.

export type Thing = {
  key: string
  to: NavigateOptions
  name: string
  /** What it is, or what plays in it now. */
  about: string
  /** The computer it runs on, or who keeps the site. */
  where: string
  /** Only what is worth a word: one that runs says nothing. */
  says: Says | null
  href: string | null
  /** 32 px, or 64. */
  picture: (size: 1 | 2) => ReactNode
  /** Its page, as it was when it went live. */
  shot: string | null
}

const small = (s: string) =>
  /^\p{Lu}\p{Ll}/u.test(s) ? `${s.charAt(0).toLowerCase()}${s.slice(1)}` : s

/** What is wrong is in the colour of what is wrong, and in words; what waits is in ink. */
const ink = ({ dot }: Says) => (dot === 'bad' || dot === 'warn' ? 'text-bad' : 'text-foreground')

const Where = ({ thing: { where, says } }: { thing: Thing }) => (
  <>
    {where}
    {says !== null && (
      <>
        , <span className={ink(says)}>{small(says.says)}</span>
      </>
    )}
  </>
)

const NAME =
  'block truncate font-medium text-foreground text-ui leading-5 decoration-2 decoration-gold underline-offset-4 group-hover/tile:underline'

/** Opens the app itself; the rest of its tile is its page here. */
function Go({ href, name, className }: { href: string; name: string; className?: string }) {
  return (
    <a
      href={href}
      target="_blank"
      rel="noreferrer"
      aria-label={`Open ${name}`}
      title={`Open ${name}`}
      className={cn(
        'z-2 grid size-[30px] flex-none place-items-center rounded-lg bg-background text-muted-foreground opacity-0 shadow-edge transition-opacity duration-[120ms] hover:bg-pick hover:text-foreground focus-visible:opacity-100 group-focus-within/tile:opacity-100 group-hover/tile:opacity-100 [@media(hover:none)]:hidden',
        className,
      )}
    >
      <ArrowUpRightIcon className="size-4" />
    </a>
  )
}

export function AppTile({ thing }: { thing: Thing }) {
  const { to, name, about, href, picture, says } = thing
  return (
    <li className="group/tile relative min-w-0 max-rail:border-line max-rail:border-b">
      <Link
        {...to}
        activeProps={{}}
        className="grid min-h-16 grid-cols-[64px_minmax(0,1fr)] items-center gap-x-4 text-foreground no-underline hover:no-underline max-rail:min-h-[88px]"
      >
        <span className={says?.says === 'Off' ? 'opacity-45' : undefined}>{picture(2)}</span>
        <span className="min-w-0 text-muted-foreground text-note">
          <b className={NAME} title={name}>
            {name}
          </b>
          <span className="block truncate">{about}</span>
          <span className="block truncate">
            <Where thing={thing} />
          </span>
        </span>
      </Link>
      {href !== null && (
        <Go href={href} name={name} className="absolute top-1/2 right-0 -translate-y-1/2" />
      )}
    </li>
  )
}

/** One of your own: what it looks like, and its name under it. */
export function Shot({ thing }: { thing: Thing }) {
  const { to, name, about, href, picture, shot } = thing
  const [bad, setBad] = useState(false)
  return (
    <li className="group/tile relative min-w-0">
      <Link
        {...to}
        activeProps={{}}
        className="block text-foreground no-underline hover:no-underline"
      >
        <span className="relative grid aspect-16/10 place-items-center overflow-hidden rounded-lg after:absolute after:inset-0 after:rounded-[inherit] after:shadow-[inset_0_0_0_1px_var(--edge)]">
          {shot === null || bad ? (
            picture(2)
          ) : (
            <img
              src={shot}
              alt=""
              loading="lazy"
              decoding="async"
              onError={() => setBad(true)}
              className="absolute inset-0 size-full object-cover object-top"
            />
          )}
        </span>
        <span className="mt-2.5 block min-w-0 text-muted-foreground text-note">
          <b className={NAME} title={name}>
            {name}
          </b>
          <span className="block truncate">{about}</span>
          <span className="block truncate">
            <Where thing={thing} />
          </span>
        </span>
      </Link>
      {href !== null && <Go href={href} name={name} className="absolute top-2 right-2" />}
    </li>
  )
}

export function AppRow({ thing }: { thing: Thing }) {
  const { to, name, about, where, href, picture, says } = thing
  return (
    <li className="group/tile relative border-line border-t">
      <Link
        {...to}
        activeProps={{}}
        className="grid min-h-[60px] grid-cols-[32px_minmax(0,1.2fr)_minmax(0,1.6fr)_minmax(0,1fr)_minmax(0,1fr)_30px] items-center gap-x-[18px] py-2 text-muted-foreground text-ui no-underline hover:no-underline @max-[46rem]/table:grid-cols-[32px_minmax(0,1fr)_auto]"
      >
        {picture(1)}
        <span className="min-w-0">
          <b className={NAME} title={name}>
            {name}
          </b>
          <span className="hidden truncate text-note @max-[46rem]/table:block">{about}</span>
        </span>
        <span className="truncate @max-[46rem]/table:hidden">{about}</span>
        <span className="truncate @max-[46rem]/table:hidden">{where}</span>
        <span className={cn('truncate', says !== null && ink(says))}>
          {says === null ? 'Running' : says.says}
        </span>
      </Link>
      {href !== null && (
        <Go href={href} name={name} className="absolute top-1/2 right-0 -translate-y-1/2" />
      )}
    </li>
  )
}
