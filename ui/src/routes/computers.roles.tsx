import { createFileRoute } from '@tanstack/react-router'
import { Roles } from '../components/device/roles'
import { RolesWaiting } from '../components/device/waiting'
import { GuardedAwait } from '../components/error'
import { PlaceHead } from '../components/place-head'
import { fetchModuleSwitches } from '../server/modules'
import { fetchMachinesFn } from '../server/nodes'
import { fetchPlacement } from '../server/placement'
import { fetchHomesFn } from '../server/placing'

// What each device does for the others.

export const Route = createFileRoute('/computers/roles')({
  loader: () => ({
    roles: Promise.all([
      fetchPlacement(),
      fetchModuleSwitches(),
      // Only for what a computer last said it was asked.
      fetchMachinesFn().catch(() => null),
      fetchHomesFn().catch(() => null),
    ]),
  }),
  component: () => (
    <>
      <PlaceHead page="/computers/roles" />
      <GuardedAwait
        resetKey="/computers/roles"
        promise={Route.useLoaderData().roles}
        fallback={<RolesWaiting />}
      >
        {([placement, switches, machines, where]) => (
          <Roles placement={placement} switches={switches} machines={machines} where={where} />
        )}
      </GuardedAwait>
    </>
  ),
})
