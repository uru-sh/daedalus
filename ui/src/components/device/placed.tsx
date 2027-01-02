import type { AppLibrary, PlacedApp } from '../../host/controller/generated'
import { AddressRow } from '../address/row'
import type { Has } from '../address/use-addresses'
import { ItsFiles } from '../files/its-files'
import { Choices } from '../placed/choices'
import { says } from '../placed/says'
import { Details, Nothing, Wrong } from './kit'
import { State } from './overview'

/** An app you put on this computer that does not run there now: how it stands, and what to do. */
export function PlacedHere({
  p,
  libraries,
  has,
  onChanged,
}: {
  p: PlacedApp
  /** What people brought to it on this computer. */
  libraries: readonly AppLibrary[]
  has: Has
  onChanged: () => unknown
}) {
  const { dot, words, sub } = says(p)
  return (
    <Details
      title={p.name}
      place="device/work#App"
      note="App"
      aside={<State dot={dot}>{words}</State>}
    >
      {sub !== null && (p.is === 'stuck' ? <Wrong>{sub}</Wrong> : <Nothing>{sub}</Nothing>)}
      {libraries.length > 0 && (
        <div>
          <ItsFiles libraries={libraries} on={p.computerName} />
        </div>
      )}
      <Choices p={p} libraries={libraries} onChanged={onChanged} />
      {/* One that does not run is still open, until somebody closes it. */}
      <AddressRow app={p.app} name={p.name} has={has} />
    </Details>
  )
}
