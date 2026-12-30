import type { ReactNode } from 'react'
import { ActionSlot, PartsBlock, PartsPage, StateSlot } from '../../components/parts'
import { Inside, WayUp } from '../../components/place-head'
import type { At } from '../../components/shell/open'
import { Together } from '../../components/together'
import { homeComputer } from '../../lib/home-computer'
import { ComputerPicture } from '../dots'

const AT: At = { kind: 'page', key: '/computers/home' }

/** The first page of the home computer: its picture, its name and how it is, over all it shows. */
export function HomeHead({
  state,
  aside,
  coming,
  children,
}: {
  state: ReactNode
  aside: ReactNode
  /** Its shape, until its parts have their first answer. */
  coming: ReactNode
  children: ReactNode
}) {
  return (
    <PartsPage>
      <WayUp at={AT} />
      <header className="mb-7 flex flex-wrap items-center gap-x-6 gap-y-5 max-rail:gap-x-5">
        <span className="max-rail:hidden">
          <ComputerPicture kind="server" size={3} />
        </span>
        <span className="rail:hidden">
          <ComputerPicture kind="server" size={2} />
        </span>
        <div className="min-w-0 flex-1">
          <h1
            data-page-title
            className="m-0 -ml-[0.05em] text-balance text-title [overflow-wrap:anywhere]"
          >
            {homeComputer()}
          </h1>
          <div className="mt-2 text-state">
            {state} <StateSlot />
          </div>
        </div>
        <div className="flex flex-none gap-2.5 max-rail:basis-full max-rail:[&>*]:flex-1">
          {aside}
          <ActionSlot />
        </div>
      </header>
      <Inside at={AT} />
      <Together fallback={coming}>
        {children}
        <PartsBlock />
      </Together>
    </PartsPage>
  )
}
