import { createFileRoute } from '@tanstack/react-router'
import { LookApps, LookAppsSoon } from '../components/apps/look/list'
import { GuardedAwait } from '../components/error'
import { fetchList } from '../components/every-app'
import { type GroupId, isGroup } from '../lib/app-groups'

// Every app, by what it is for.
export const Route = createFileRoute('/apps/')({
  validateSearch: (search: Record<string, unknown>): { tab?: GroupId } =>
    isGroup(search.tab) ? { tab: search.tab } : {},
  // One group or another is one read.
  loader: () => ({ list: fetchList() }),
  component: AppsRoute,
})

function AppsRoute() {
  const { list } = Route.useLoaderData()
  const { tab } = Route.useSearch()
  // The router keeps a word it does not know in the search: a group that is none is all.
  const group = isGroup(tab) ? tab : null

  return (
    <GuardedAwait resetKey="apps" slot="list" promise={list} fallback={<LookAppsSoon />}>
      {([data, switches]) => <LookApps group={group} list={data} switches={switches} />}
    </GuardedAwait>
  )
}
