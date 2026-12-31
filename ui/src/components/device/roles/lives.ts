import type { Duty, LivesApp, LivesOn } from '../../../host/controller/generated'

const DUTY: Record<Duty, string | null> = {
  settings: 'the settings',
  'sign-in': 'sign-in',
  unknown: null,
}

/** What a computer has beside its apps, in one line; `duties` are the first computer's. */
export function besides(c: LivesOn, duties: readonly Duty[]): string {
  const all = [
    ...(c.id === null ? duties.map((d) => DUTY[d]) : []),
    c.database ? 'a database' : null,
    c.door ? 'a door' : null,
  ].filter((w) => w !== null)
  const last = all.pop()
  if (last === undefined) return 'It runs no apps'
  return `Has ${all.length === 0 ? last : `${all.join(', ')} and ${last}`}`
}

/** What is worth knowing of an app there; mostly nothing. */
export function noteOf(a: LivesApp): string | null {
  const moved =
    a.moved === 0 ? null : a.moved === 1 ? 'moved once' : `moved ${String(a.moved)} times`
  const notes = [a.off ? 'off, its data is here' : null, ...a.parts, moved]
  return notes.filter((w) => w !== null).join(' · ') || null
}
