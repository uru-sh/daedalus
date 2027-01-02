import { createFileRoute } from '@tanstack/react-router'
import { LookActivity } from '../look/happened/activity'
import { fetchActivity } from '../server/runs'

// What happened, by day: updates, new versions of your apps, settings, restarts, computers.

const MANY = 100

export const Route = createFileRoute('/lately')({
  loader: () => ({ first: fetchActivity({ data: { limit: MANY } }) }),
  component: Lately,
})

function Lately() {
  const { first } = Route.useLoaderData()
  return <LookActivity first={first} many={MANY} />
}
