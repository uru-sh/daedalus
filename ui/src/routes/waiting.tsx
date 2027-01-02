import { createFileRoute } from '@tanstack/react-router'
import { LookWaiting } from '../look/happened/waiting'
import { fetchDates } from '../server/runs'

// Everything that waits for the owner, by how soon, and what renews without them.

export const Route = createFileRoute('/waiting')({
  loader: () => ({ dates: fetchDates() }),
  component: WaitingPage,
})

function WaitingPage() {
  const { dates } = Route.useLoaderData()
  return <LookWaiting dates={dates} />
}
