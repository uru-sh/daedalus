import type { HomeApp } from '../../host/controller/generated'

/** "285 MB", "1.5 GB", from MB. */
export const sizeOf = (mb: number): string =>
  mb < 1000 ? `${String(mb)} MB` : `${String(Math.round((mb / 1024) * 10) / 10)} GB`

/** Why none of them starts, where that is the same for all that are on: it is said once, over them. */
export function sharedProblem(apps: readonly Pick<HomeApp, 'is' | 'problem'>[]): string | null {
  const on = apps.filter((a) => a.is === 'coming' || a.is === 'runs')
  const why = on[0]?.problem ?? null
  return on.length > 1 && on.every((a) => a.problem === why) ? why : null
}

/** Where an app opens for whoever looks at this page. A server's apps have a name on the computers
 * and phones of the home alone, so its page opens them only when it was reached by such a name. */
export function opensAt(
  address: string | null,
  server: boolean,
  page: { hostname: string; port: string },
): string | null {
  if (address === null || !server) return address
  if (!page.hostname.endsWith('.localhost')) return null
  return page.port === '' ? address : `${address}:${page.port}`
}
