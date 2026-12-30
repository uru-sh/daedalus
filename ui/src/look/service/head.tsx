import { type ReactNode, useMemo, useState } from 'react'
import { WayUp } from '../../components/place-head'
import { HeroSlot } from '../../components/service/parts'
import type { At } from '../../components/shell/open'
import { AppPicture } from '../dots'
import { pictureOf } from '../mark'

/** The head of a service's own page: its picture, its name, what it is, and what can be done. What a
 *  module under it brings as its own buttons comes up here, before the page's own. */
export function LookServiceHead({
  at,
  id,
  name,
  line,
  wrong,
  opens = false,
  actions,
  children,
}: {
  at: At
  /** Its picture goes by this. */
  id: string
  name: string
  line: string
  /** Said only when it is not as it should be. */
  wrong: ReactNode
  /** `actions` already opens it: a module under it adds no second way. */
  opens?: boolean
  /** One gold button at most, the last. */
  actions?: ReactNode
  children: ReactNode
}) {
  const [slot, setSlot] = useState<HTMLElement | null>(null)
  const hero = useMemo(() => ({ at: slot, opens }), [slot, opens])
  const picture = pictureOf(id)
  return (
    <>
      <WayUp at={at} />
      <header className="mb-[30px] grid grid-cols-1 items-center gap-x-8 gap-y-[18px] @min-[62rem]/page:grid-cols-[minmax(0,1fr)_auto]">
        <div className="flex min-w-0 items-center gap-4 rail:gap-[22px]">
          <AppPicture id={picture} name={name} size={2} className="self-start rail:hidden" />
          <AppPicture id={picture} name={name} size={3} className="self-start max-rail:hidden" />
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
        <div className="flex flex-wrap items-center justify-end gap-2.5 has-[>span:only-child:empty]:hidden max-rail:[&>*]:flex-1">
          <span ref={setSlot} className="contents" />
          {actions}
        </div>
      </header>
      <HeroSlot value={hero}>{children}</HeroSlot>
    </>
  )
}
