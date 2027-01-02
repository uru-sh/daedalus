import { Link } from '@tanstack/react-router'
import { type ReactNode, useEffect, useRef } from 'react'
import type { Open } from '../components/shell/open'
import { deviceTo } from '../components/shell/open'
import { BarTip, useBarTip } from '../components/shell/tip'
import { Bar as Soon } from '../components/skeleton'
import { THIS_COMPUTER } from '../components/this-computer/frame'
import { useOwn } from '../components/this-computer/own'
import type { Account } from '../core/settings/types'
import { client } from '../lib/client'
import { hasOwnPage, thisDevice } from '../lib/client/device'
import { SEARCH_KEY } from '../lib/client/keys'
import { cn } from '../lib/cn'
import type { ModuleManifest } from '../lib/modules/manifest'
import { useSettled } from '../lib/settled'
import { Icon, type IconName, Name } from './dots'
import { FIRST, SETTINGS_LINE, second, useLine } from './menu'
import { type Count, useCounts } from './reads'

// The menu at the left. It never changes with the page: what is inside an app or a computer is a row
// of tabs on its own page. On a tablet that stands, or folded by hand, it keeps its pictures.

const LINE = cn(
  'relative flex h-9 w-full flex-none cursor-pointer select-none items-center gap-3 rounded-lg border-0 bg-transparent px-3 text-left',
  'text-muted-foreground text-ui no-underline transition-colors duration-[120ms] hover:text-foreground hover:no-underline [&>svg]:text-foreground',
  'nav-collapsed:h-11 nav-collapsed:justify-center nav-collapsed:gap-0 nav-collapsed:px-0',
)
const ON = 'bg-pick font-medium text-foreground'
const WORD = 'min-w-0 truncate nav-collapsed:hidden'
const END = 'ml-auto flex-none whitespace-nowrap font-normal text-note nav-collapsed:hidden'

const tipOf = (label: string, count: Count) =>
  count === undefined ? label : `${label}, ${count.bad ?? String(count.n)}`

export function LookBar({
  open,
  modules,
  account,
  peek,
  alone,
  onClose,
  onSearch,
}: {
  open: Open
  modules: readonly ModuleManifest[]
  account: Promise<Account | null>
  peek: boolean
  alone: boolean
  onClose: () => void
  onSearch: () => void
}) {
  const bar = useRef<HTMLElement>(null)
  const tip = useBarTip(peek)
  useEffect(() => {
    if (!peek) return
    const out = (e: PointerEvent) => {
      if (e.target instanceof Node && bar.current?.contains(e.target) !== true) onClose()
    }
    document.addEventListener('pointerdown', out)
    return () => document.removeEventListener('pointerdown', out)
  }, [peek, onClose])
  return (
    <nav
      ref={bar}
      aria-label="Main"
      data-place="frame/bar"
      {...tip.on}
      className={cn(
        'fixed inset-y-0 left-0 z-20 flex w-(--sidebar-w) flex-col overflow-y-auto bg-background [scrollbar-width:none] max-rail:hidden',
        'pt-[calc(28px+var(--inset-top))] pr-4 pb-[calc(20px+env(safe-area-inset-bottom))] pl-[calc(16px+env(safe-area-inset-left))]',
        'nav-collapsed:pr-3 nav-collapsed:pl-[calc(12px+env(safe-area-inset-left))]',
        // The three buttons of a Mac's window stand over the name.
        'lights:pt-[calc(52px+var(--inset-top))]',
        peek && 'z-40 w-[calc(var(--bar)+env(safe-area-inset-left))] shadow-[1px_0_0_var(--edge)]',
      )}
    >
      <Link
        to={alone ? THIS_COMPUTER : '/'}
        aria-label="Uru"
        className="mb-[26px] flex h-6 flex-none items-center px-3 text-foreground nav-collapsed:justify-center nav-collapsed:px-0"
      >
        <Name />
      </Link>
      {alone ? <SignIn /> : <Lines {...{ open, modules, account, onSearch }} />}
      <BarTip at={tip.at} />
    </nav>
  )
}

function Lines({
  open,
  modules,
  account,
  onSearch,
}: {
  open: Open
  modules: readonly ModuleManifest[]
  account: Promise<Account | null>
  onSearch: () => void
}) {
  const at = useLine(open)
  const counts: Record<string, Count> = useCounts()
  const line = ({ id, label, icon, to }: (typeof FIRST)[number], end?: ReactNode) => (
    <Link
      key={id}
      {...to}
      activeProps={{}}
      aria-current={at === id && !open.own ? 'page' : undefined}
      aria-label={tipOf(label, counts[id])}
      data-tip={tipOf(label, counts[id])}
      className={cn(LINE, at === id && !open.own && ON)}
    >
      <Icon name={icon} />
      <span className={WORD}>{label}</span>
      {end ?? <Tally count={counts[id]} />}
    </Link>
  )
  return (
    <>
      <button
        type="button"
        className={LINE}
        onClick={onSearch}
        aria-label="Search"
        data-tip={`Search  ${SEARCH_KEY}`}
      >
        <Icon name="search" />
        <span className={WORD}>Search</span>
        <kbd className={cn(END, 'font-sans')}>{SEARCH_KEY}</kbd>
      </button>
      <div className="h-5 flex-none" />
      {FIRST.map((l) => line(l))}
      {hasOwnPage && <OwnLine on={open.own} />}
      <div className="h-5 flex-none" />
      {second(modules).map((l) => line(l))}
      <div className="min-h-5 flex-1" />
      <div data-place="frame/account#Menu">{line(SETTINGS_LINE, <Person account={account} />)}</div>
    </>
  )
}

function Tally({ count }: { count: Count }) {
  if (count === undefined) return null
  return (
    <span className={cn(END, count.bad !== undefined && 'text-bad')}>{count.bad ?? count.n}</span>
  )
}

function Person({ account }: { account: Promise<Account | null> }) {
  const a = useSettled('account', account)
  if (a === undefined)
    return (
      <span className={cn(END, 'w-10')}>
        <Soon h={10} />
      </span>
    )
  return a === null ? null : <span className={cn(END, 'max-w-24 truncate')}>{a.name}</span>
}

const SYSTEMS: Record<string, IconName> = {
  macos: 'mac',
  windows: 'windows',
  linux: 'linux',
  ios: 'iphone',
  ipados: 'iphone',
}

/** The device the app runs on, one press away wherever the page is. */
function OwnLine({ on }: { on: boolean }) {
  const own = useOwn()
  return (
    <Link
      {...deviceTo(null)}
      activeProps={{}}
      aria-current={on ? 'page' : undefined}
      aria-label={thisDevice()}
      data-tip={thisDevice()}
      className={cn(LINE, on && ON)}
    >
      <Icon name={SYSTEMS[own?.os ?? ''] ?? 'computers'} />
      <span className={WORD}>{thisDevice()}</span>
    </Link>
  )
}

/** The home, while this app is not signed in to it: it is there, and one press opens it. */
function SignIn() {
  const can = useOwn()?.canSignIn === true
  return (
    <Link
      {...deviceTo(null)}
      activeProps={{}}
      aria-label="Your home, sign in"
      data-tip="Your home, sign in"
      data-place="frame/bar#Your home"
      className={LINE}
      onClick={() => {
        // What goes wrong is said on the page this opens.
        if (can) void client.computer?.ask({ do: 'let_in', tunnel: false }).catch(() => undefined)
      }}
    >
      <Icon name="home" />
      <span className={WORD}>Your home</span>
      <span className={cn(END, 'text-foreground')}>Sign in</span>
    </Link>
  )
}
