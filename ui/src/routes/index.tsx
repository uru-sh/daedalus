import { createFileRoute } from '@tanstack/react-router'
import { fetchList } from '../components/every-app'
import { LookHome } from '../look/home'

// Home: whether everything is fine, what is on, the way into each app, what waits for the owner and
// what happened.

export const Route = createFileRoute('/')({
  loader: () => ({ apps: fetchList() }),
  component: LookHome,
})
