import type { ReactNode } from 'react'
import { WayUp } from '../components/place-head'
import type { At } from '../components/shell/open'
import { AppPicture } from './dots'

/** The head of an app's own page: its picture, its name, what it is, and what can be done with it. */
export function AppHead({
  at,
  id,
  name,
  line,
  wrong,
  actions,
}: {
  at: At
  /** Its picture goes by this. */
  id: string
  name: string
  line: string
  /** Said only when it is not as it should be. */
  wrong: ReactNode
  /** One gold button at most. */
  actions: ReactNode
}) {
  return (
    <>
      <WayUp at={at} />
      <header className="mb-[30px] grid grid-cols-1 items-center gap-x-8 gap-y-[18px] @min-[62rem]/page:grid-cols-[minmax(0,1fr)_auto]">
        <div className="flex min-w-0 items-center gap-4 rail:gap-[22px]">
          <AppPicture id={id} name={name} size={2} className="rail:hidden" />
          <AppPicture id={id} name={name} size={3} className="max-rail:hidden" />
          <div className="min-w-0">
            <h1
              data-page-title
              className="m-0 -ml-[0.05em] min-w-0 text-balance text-title [overflow-wrap:anywhere]"
            >
              {name}
            </h1>
            {line !== '' && (
              <p className="m-0 mt-1.5 max-w-[44rem] text-pretty text-state">{line}</p>
            )}
            {wrong !== null && <p className="m-0 mt-1 text-state">{wrong}</p>}
          </div>
        </div>
        <div className="flex flex-wrap items-center justify-end gap-2.5 empty:hidden max-rail:[&>*]:flex-1">
          {actions}
        </div>
      </header>
    </>
  )
}
