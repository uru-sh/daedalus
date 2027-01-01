import type { ReactNode } from 'react'
import { ActionSlot, PartsBlock, PartsPage, StateSlot } from '../../components/parts'
import { Inside, WayUp } from '../../components/place-head'
import type { At } from '../../components/shell/open'
import { Together } from '../../components/together'
import { homeComputer } from '../../lib/home-computer'
import { ThingTitle } from '../thing-title'
import { HowItIs } from './how'

const AT: At = { kind: 'page', key: '/computers/home' }

/** The first page of the home computer: its head over all it shows. */
export function HomeHead({
  aside,
  coming,
  children,
}: {
  aside: ReactNode
  /** Its shape, until its parts have their first answer. */
  coming: ReactNode
  children: ReactNode
}) {
  return (
    <PartsPage>
      <WayUp at={AT} />
      <ThingTitle
        face={{ computer: 'server' }}
        name={homeComputer()}
        line={
          <>
            <HowItIs /> <StateSlot />
          </>
        }
        aside={
          <>
            {aside}
            <ActionSlot />
          </>
        }
      />
      <Inside at={AT} />
      <Together fallback={coming}>
        {children}
        <PartsBlock />
      </Together>
    </PartsPage>
  )
}
