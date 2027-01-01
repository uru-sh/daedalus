// The one switch of the new look, off until every page wears it. `?look=new` turns it on in this
// browser and `?look=old` off again. When it goes (16.10), `either(old, next)` becomes `next`.

const KEY = 'daedalus:look'

function read(): boolean {
  if (typeof window === 'undefined') return false
  try {
    const asked = new URLSearchParams(window.location.search).get('look')
    if (asked === 'new') localStorage.setItem(KEY, 'new')
    if (asked === 'old') localStorage.removeItem(KEY)
    return localStorage.getItem(KEY) === 'new'
  } catch {
    return false
  }
}

/** Read once: a page is wholly in one look. */
export const LOOK = read()

/** What the pages wear now, or what they wear in the new look. */
export const either = <T>(old: T, next: T): T => (LOOK ? next : old)
