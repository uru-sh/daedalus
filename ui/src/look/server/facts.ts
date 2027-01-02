import type { DatasetFacts, ReplicationPair, ZpoolFacts } from '../../lib/dashboard/host-facts'
import { duration } from '../../lib/format'
import { holds } from '../../modules/system/view/holds'

// What the pages of the home computer say of its figures, in words.

/** "6 days", "3 hours": a length of time without short forms. */
export const long = (seconds: number | null): string =>
  duration(seconds)
    .replace(/^(\d+) ?m(in)?$/, (_, n: string) => `${n} ${n === '1' ? 'minute' : 'minutes'}`)
    .replace(/^(\d+) ?h$/, (_, n: string) => `${n} ${n === '1' ? 'hour' : 'hours'}`)
    .replace(/^(\d+) ?d$/, (_, n: string) => `${n} ${n === '1' ? 'day' : 'days'}`)

/** Where a line mostly is: from its tenth part to its nine tenths. Null while there is too little. */
export function usual(line: readonly (number | null)[]): [low: number, high: number] | null {
  const read = line.filter((v): v is number => v !== null).sort((a, b) => a - b)
  if (read.length < 10) return null
  const at = (share: number) => read[Math.round((read.length - 1) * share)] ?? 0
  return [Math.round(at(0.1)), Math.round(at(0.9))]
}

type Fill = { name: string; bytes: number }
const inside = (pool: ZpoolFacts, datasets: readonly DatasetFacts[]): Fill[] =>
  datasets
    .filter((d) => d.name.startsWith(`${pool.name}/`) && d.name.split('/').length === 2)
    .map((d) => ({ name: holds(d.name), bytes: d.usedBytes }))

/** What fills some disks together, the largest first, and the rest of it as "Other". */
export function fills(
  pools: readonly ZpoolFacts[],
  datasets: readonly DatasetFacts[],
  most = 4,
): Fill[] {
  const named = new Map<string, number>()
  for (const { name, bytes } of pools.flatMap((p) => inside(p, datasets)))
    named.set(name, (named.get(name) ?? 0) + bytes)
  const all = [...named].map(([name, bytes]) => ({ name, bytes })).sort((a, b) => b.bytes - a.bytes)
  const shown = all.slice(0, most)
  const used = pools.reduce((n, p) => n + p.allocBytes, 0)
  const size = pools.reduce((n, p) => n + p.sizeBytes, 0)
  const other = used - shown.reduce((n, x) => n + x.bytes, 0)
  return other > size / 500 ? [...shown, { name: 'Other', bytes: other }] : shown
}

/** Made again from the settings of the home: nothing is lost with it. */
const MADE_AGAIN = new Set(['nix', 'root', 'backup', 'daedalus-builds'])

/** The largest thing of which there is one copy alone, and whether two disks keep it. */
export function alone(
  pools: readonly ZpoolFacts[],
  datasets: readonly DatasetFacts[],
  pairs: readonly Pick<ReplicationPair, 'source'>[],
): (Fill & { mirrored: boolean }) | null {
  const copied = new Set(pairs.map((p) => p.source))
  const left = datasets
    .filter((d) => {
      const [pool, name, more] = d.name.split('/')
      return pool !== undefined && name !== undefined && more === undefined && !MADE_AGAIN.has(name)
    })
    .filter((d) => !copied.has(d.name) && !pairs.some((p) => p.source.startsWith(`${d.name}/`)))
    .sort((a, b) => b.usedBytes - a.usedBytes)[0]
  if (left === undefined || left.usedBytes === 0) return null
  const pool = pools.find((p) => left.name.startsWith(`${p.name}/`))
  return {
    name: holds(left.name),
    bytes: left.usedBytes,
    mirrored: pool?.vdevs.some((v) => v.name.startsWith('mirror')) === true,
  }
}

/** One of a thing or several: "Films is" would be wrong, "Films are" is not. */
export const isMany = (name: string): boolean => /s$/.test(name) || / and /.test(name)
