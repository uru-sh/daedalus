import { createFileRoute } from '@tanstack/react-router'
import { LookBuild } from '../components/apps/look/build'
import { isAppName } from '../lib/hostname'
import { MissingPage } from '../look/failed'
import { fetchBuild, fetchBuildApp } from '../server/builds'

export const Route = createFileRoute('/apps_/$name/builds/$id')({
  loader: async ({ params }) => {
    // The server functions refuse a name that is not an app's (lib/hostname
    // isAppName), and a hand-edited URL deserves this page's own "no such
    // build", not an error boundary.
    if (!isAppName(params.name)) return { app: null, build: null }
    const [app, build] = await Promise.all([
      fetchBuildApp({ data: { app: params.name } }),
      fetchBuild({ data: { app: params.name, id: params.id } }),
    ])
    return { app, build }
  },
  component: BuildPage,
})

function BuildPage() {
  const { app, build } = Route.useLoaderData()
  const { name } = Route.useParams()
  if (build === null) return <MissingPage />
  return <LookBuild key={build.id} name={name} app={app} initial={build} />
}
