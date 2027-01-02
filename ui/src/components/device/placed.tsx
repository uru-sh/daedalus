import type { PlacedApp } from '../../host/controller/generated'
import { AddressRow } from '../address/row'
import type { Has } from '../address/use-addresses'
import { Choices } from '../placed/choices'
import { says } from '../placed/says'
import { Details, Nothing, Wrong } from './kit'
import { State } from './overview'

/** An app you put on this computer that does not run there now: how it stands, and what to do. */
export function PlacedHere({
  p,
  has,
  onChanged,
}: {
  p: PlacedApp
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
      <Choices p={p} onChanged={onChanged} />
      {/* One that does not run is still open, until somebody closes it. */}
      <AddressRow app={p.app} name={p.name} has={has} />
    </Details>
  )
}
