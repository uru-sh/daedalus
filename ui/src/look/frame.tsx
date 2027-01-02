import type { ReactNode } from 'react'
import type { Open } from '../components/shell/open'
import { PhoneTop } from '../components/shell/phone'
import { Tips } from '../components/shell/tips'
import type { Account } from '../core/settings/types'
import type { ModuleManifest } from '../lib/modules/manifest'
import type { ThemeChoice } from '../lib/theme'
import { LookBar } from './bar'
import { PhoneBar } from './phone-bar'
import { Toasts } from './toast'

/**
 * The frame of the new look: the menu at the left and the page on the same paper, nothing between
 * them. The page's own edges are `--page-*` (look.css), so that Home's picture can reach the window's.
 */
export function Frame({
  open,
  modules,
  account,
  theme,
  alone,
  peek,
  searching,
  onSearch,
  onClose,
  foot,
  children,
}: {
  open: Open
  modules: readonly ModuleManifest[]
  account: Promise<Account | null>
  theme: ThemeChoice
  alone: boolean
  peek: boolean
  searching: boolean
  onSearch: (open: boolean) => void
  onClose: () => void
  /** What lies over the foot of the page. */
  foot: ReactNode
  children: ReactNode
}) {
  const search = () => onSearch(true)
  return (
    <>
      <LookBar {...{ open, modules, account, peek, alone, onClose }} onSearch={search} />
      <main className="relative ml-(--sidebar-w) min-h-dvh overflow-x-clip bg-background max-rail:ml-0 min-[77.5rem]:[body:has([data-side-panel])_&]:pr-[448px]">
        <PhoneTop {...{ open, alone, account, theme }} onSearch={search} />
        <div className="pt-[calc(var(--page-top)+var(--inset-top))] pr-(--page-right) pb-14 pl-(--page-left) max-rail:pt-[max(var(--page-top),calc(16px+var(--inset-top)))] max-rail:pb-[calc(106px+env(safe-area-inset-bottom))] max-rail:[[data-phone-bar]+&]:pt-3">
          <div className="@container/page relative max-w-[1400px] [&:has([data-home])]:max-w-none">
            {children}
          </div>
        </div>
        {foot}
      </main>
      <Tips />
      <Toasts />
      {!alone && <PhoneBar {...{ open, searching, onSearch }} />}
    </>
  )
}
