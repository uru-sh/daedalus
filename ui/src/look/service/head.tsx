import { type ReactNode, useMemo, useState } from 'react'
import { WayUp } from '../../components/place-head'
import { HeroSlot } from '../../components/service/parts'
import type { At } from '../../components/shell/open'
import { pictureOf } from '../mark'
import { ThingTitle } from '../thing-title'

/** The head of a service's first page. What a module under it brings as its own buttons comes up here,
 *  before the page's own. */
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
  return (
    <>
      <WayUp at={at} />
      <ThingTitle
        face={{ app: pictureOf(id) }}
        name={name}
        line={line}
        wrong={wrong}
        aside={
          <>
            <span ref={setSlot} className="contents" />
            {actions}
          </>
        }
      />
      <HeroSlot value={hero}>{children}</HeroSlot>
    </>
  )
}
