import type { FolderBoard, FolderLine, FolderUnit } from './folders'
import { folderOf } from './folders'
import { bytes, DASH, duration, ms, num, pct } from './format'
import type { ModuleManifest } from './modules/manifest'
import type { PageValues } from './operation-types'
import { placeOf } from './places'

// The boards of an app that is a folder: its page.json says which, its answers fill them
// (contract, section 5). Everything here came from an app, so every value is checked and becomes
// text or a number, never markup, an address or a name of something else.

type Row = Readonly<Record<string, unknown>>

/** `all.late`, of the values an app answered. */
export function taken(values: PageValues | null, path: string): unknown {
  const [read = '', take = ''] = path.split('.')
  return values?.reads[read]?.[take] ?? null
}

export const rowsOf = (values: PageValues | null, path: string): readonly Row[] => {
  const list = taken(values, path)
  return Array.isArray(list)
    ? list.filter((r): r is Row => typeof r === 'object' && r !== null && !Array.isArray(r))
    : []
}

const UNITS: Record<FolderUnit, (v: number) => string> = {
  bytes,
  seconds: duration,
  percent: (v) => pct(v, v < 10 ? 1 : 0),
  ms,
  mbps: (v) => `${num(v, v < 10 ? 1 : 0)} Mbps`,
}

/** A number in its unit. */
export const inUnit = (v: number, unit: FolderUnit | undefined): string =>
  unit === undefined ? num(v, 2) : (UNITS[unit]?.(v) ?? num(v, 2))

export function written(value: unknown, unit?: FolderUnit): string {
  if (typeof value === 'number') return inUnit(value, unit)
  if (typeof value === 'boolean') return value ? 'Yes' : 'No'
  return typeof value === 'string' && value !== '' ? value : DASH
}

/** The moments and numbers of a chart, oldest first. A row without one of the two is no point. */
export function pointsOf(values: PageValues | null, line: FolderLine) {
  const points = rowsOf(values, line.rows).flatMap((r) => {
    const at = r[line.at]
    // A program says seconds or milliseconds since 1970, or a date.
    const time =
      typeof at === 'number'
        ? at < 1e11
          ? at * 1000
          : at
        : Date.parse(typeof at === 'string' ? at : '')
    const value = r[line.value]
    return typeof value === 'number' && Number.isFinite(time) ? [{ time, value }] : []
  })
  return points.sort((a, b) => a.time - b.time)
}

/** Why a board is not whole, or null: a read it shows had no answer, or no key. */
export function missing(board: FolderBoard, values: PageValues, name: string): string | null {
  const reads = [
    ...(board.facts ?? []).map((f) => f.value),
    ...(board.lines ?? []).map((l) => l.rows),
    ...(board.rows === undefined ? [] : [board.rows]),
  ].map((path) => path.split('.')[0] ?? '')
  if (reads.some((r) => values.noKey.includes(r)))
    return `${name} answers this only with a key, and this home has none for it yet.`
  return reads.some((r) => (values.reads[r] ?? null) === null) ? `${name} did not answer.` : null
}

/** The apps that show something on the first page of a place, `network` or `media`. */
export function frontOf(modules: readonly ModuleManifest[], place: string) {
  return modules.flatMap((m) =>
    m.tabs.flatMap((t) => {
      const page = `${m.id}/${t.id}`
      const folder = folderOf(t.id)
      const front = folder?.boards?.some((b) => b.front === true) === true
      if (folder === undefined || !front || t.off === true || placeOf(page)[1].id !== place)
        return []
      return [{ folder, category: m.id, service: placeOf(page)[0].id !== 'here' }]
    }),
  )
}
