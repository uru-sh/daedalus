import { useRouterState } from '@tanstack/react-router'
import { type ReactNode, useCallback, useEffect, useState } from 'react'
import type { Account } from '../../core/settings/types'
import type { ModuleManifest } from '../../lib/modules/manifest'
import { SEARCH } from '../../lib/search-event'
import type { ThemeChoice } from '../../lib/theme'
import { Frame } from '../../look/frame'
import { ConnectionNotice } from '../connection'
import { ControllerBanner } from '../controller-banner'
import { EngineOverrideBanner } from '../engine-override-banner'
import { PendingApplyBar } from '../pending-apply-bar'
import { isAlone, useOwn } from '../this-computer/own'
import { useOpen } from './open'
import { Search } from './search'
import { useBar } from './use-bar'
import { useKeys } from './use-keys'

/**
 * The frame around every page: the bar at the left, the page as a sheet beside it, and on a phone the
 * places at the bottom. The window scrolls, so a phone's own gestures and the router's scroll memory
 * work as everywhere; the sheet's round corners are drawn over it.
 */
export function Shell({
  children,
  theme,
  account,
  modules,
  engineOverride,
}: {
  children: ReactNode
  theme: ThemeChoice
  account: Promise<Account | null>
  modules: ModuleManifest[]
  engineOverride: boolean
}) {
  const path = useRouterState({ select: (s) => s.location.href })
  const open = useOpen(modules)
  const alone = isAlone(useOwn())
  const { peek, toggle, close } = useBar(path)
  const [searching, setSearching] = useState(false)
  const search = useCallback(() => setSearching(true), [])
  useEffect(() => {
    window.addEventListener(SEARCH, search)
    return () => window.removeEventListener(SEARCH, search)
  }, [search])
  useKeys({ open, modules, alone, peek, fold: toggle, unpeek: close, search: setSearching })
  const person = { account, theme }
  const found = (
    <Search
      open={searching}
      onOpenChange={setSearching}
      modules={modules}
      theme={theme}
      onFold={toggle}
    />
  )

  return (
    <>
      {found}
      <Frame
        {...{ open, modules, alone, peek, searching, ...person }}
        onSearch={setSearching}
        onClose={close}
        foot={<PendingApplyBar />}
      >
        <ConnectionNotice />
        <EngineOverrideBanner on={engineOverride} />
        <ControllerBanner />
        {children}
      </Frame>
    </>
  )
}
