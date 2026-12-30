// An app is updated by its store, and may come before the home does, or show an
// answer it kept from a home of 0.51. Some answers had other words then: they
// get today's here, so no page knows the old ones.
//
// Goes with all that is for 0.51 (agent/core/src/link/before.rs, `GOES_IN`),
// the home's own half (agent/src/service/web/before.rs) too.
type Bag = Record<string, unknown>

const bag = (v: unknown): Bag | null =>
  typeof v === 'object' && v !== null && !Array.isArray(v) ? (v as Bag) : null

/** `to`, from what was `from`, where the answer has only that. */
function name(v: unknown, from: string, to: string) {
  const b = bag(v)
  if (b && b[to] === undefined && b[from] !== undefined) b[to] = b[from]
}

/** The two of the five things a computer kept that are duties. */
function duties(v: unknown) {
  const b = bag(v)
  if (b && b.duties === undefined && Array.isArray(b.holds))
    b.duties = b.holds.filter((h) => h === 'settings' || h === 'sign-in')
}

/** How an app on another computer stands: `now`, `said` and `refused` then. */
function placed(v: unknown) {
  const p = bag(v)
  if (p === null || p.is !== undefined) return
  const { now, said = null, refused = null } = p
  const waits = now === 'waiting' && said !== null
  p.is = now === 'waiting' || now === 'starting' ? 'coming' : now === 'refused' ? 'stuck' : now
  p.next = waits ? null : said
  p.why = waits
    ? { word: 'no_internet', says: said }
    : refused === null
      ? null
      : { word: 'failed', says: refused }
}

/** And one of a home that a computer keeps by itself: `stands`. */
function picked(v: unknown) {
  const a = bag(v)
  if (a && a.is === undefined) a.is = a.stands === 'offered' ? 'off' : a.stands
}

/** `answer`, in the words of today. */
export function today(id: string, answer: unknown): unknown {
  const said = bag(answer)
  if (id === 'machine.list') duties(said?.here)
  if (id === 'tab.read') {
    const c = bag(said?.data)?.controller
    duties(c)
    name(c, 'capabilities', 'offers')
  }
  if (id === 'roles.list') {
    name(said, 'roles', 'offers')
    for (const m of Object.values(bag(said?.modules) ?? {})) name(m, 'provides', 'offers')
  }
  if (id === 'apps.placed' && Array.isArray(answer)) answer.forEach(placed)
  if (id === 'apps.places') placed(said?.placed)
  if (id.startsWith('home.') && Array.isArray(said?.apps)) said.apps.forEach(picked)
  return answer
}
