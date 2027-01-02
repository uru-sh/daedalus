import type {
  AddressApp,
  AddressJob,
  AddressLeft,
  AddressOpen,
  AddressPage,
  AddressStep,
} from '../../host/controller/generated'

// What the pages of an address on the internet say, and which of their screens is due.

/** What an app says of itself for this page, in its own folder: `page/internet.json`. */
export type Internet = {
  /** What passes, and what does not, said before the yes. */
  before: string[]
  /** What is set in its app on a phone. */
  phone: { says: string; values: { name: string; value: string }[] }[]
}

const OWN = new Map(
  Object.entries(
    import.meta.glob<Internet>('../../module-pages/*/internet.json', {
      eager: true,
      import: 'default',
    }),
  ).map(([path, said]) => [path.split('/').at(-2) ?? '', said]),
)

const ANY: Internet = {
  before: [
    'Cloudflare can read what passes, your passwords too.',
    'From away, a file over 100 MB does not arrive.',
  ],
  phone: [],
}

/** The apps that say something of themselves here. */
export const SAYING = [...OWN.keys()]

export const internetOf = (app: string): Internet => OWN.get(app) ?? ANY

/** What is said before the yes, in its order. */
export const beforeYes = (its: Pick<AddressApp, 'app' | 'computerName'>): string[] => [
  ...internetOf(its.app).before,
  "Cloudflare's free plan is not meant for video or many pictures. It may slow or stop them.",
  `It works while ${its.computerName} is awake.`,
]

/** A value of the phone's list. Null: there is none now. */
export const filled = (
  value: string,
  has: { header: string; key: string; home: string | null; away: string },
): string | null =>
  value === '{header}'
    ? has.header
    : value === '{key}'
      ? has.key
      : value === '{home}'
        ? has.home
        : value === '{away}'
          ? has.away
          : value

/** The first word offered for a name. */
export const labelOf = (name: string): string =>
  name
    .normalize('NFKD')
    .toLowerCase()
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')

export const STEPS: readonly AddressStep[] = ['ready', 'tunnel', 'name', 'outside']

const SAYS: Record<AddressStep, (name: string) => string> = {
  ready: (name) => `Getting ${name} ready`,
  tunnel: () => 'Making the tunnel',
  name: () => 'Making the name',
  outside: () => 'Trying it from outside',
  removing: () => 'Taking the name away',
}
export const stepSays = (step: AddressStep, name: string): string => SAYS[step](name)

export const bare = (address: string): string => address.replace(/^https?:\/\//, '')

const leftOf = (page: AddressPage, app: string) => page.left.filter((l) => l.app === app)

/** What is being done now for this app. */
function movesFor(page: AddressPage, app: string): AddressJob | null {
  const { job } = page
  if (job === null || job.over) return null
  const its = leftOf(page, app).some((l) => l.computer === job.computer)
  return job.app === app || (job.app === null && its) ? job : null
}

type Its = { its: AddressApp; address: AddressOpen }

/** How an app stands, in one line on its own page and on its computer's. */
export type Stands =
  | { is: 'nothing' }
  | { is: 'none' }
  | { is: 'moves'; job: AddressJob }
  | ({ is: 'open' } & Its)
  | ({ is: 'cut' } & Its)
  | { is: 'left'; names: AddressLeft[] }

export function standsOf(page: AddressPage | null, app: string): Stands {
  if (page === null) return { is: 'nothing' }
  const its = page.apps.find((a) => a.app === app)
  const job = movesFor(page, app)
  if (job !== null) return { is: 'moves', job }
  const address = its?.address ?? null
  if (its !== undefined && address !== null)
    return { is: address.open ? 'open' : 'cut', its, address }
  const names = leftOf(page, app)
  if (names.length > 0) return { is: 'left', names }
  return its?.runs === true && page.offered ? { is: 'none' } : { is: 'nothing' }
}

/** The screen that is due on the page of an app's address. */
export type Screen =
  | { at: 'missing' }
  | { at: 'broken'; why: string }
  | { at: 'making'; job: AddressJob }
  | { at: 'copy'; names: string[] }
  | ({ at: 'open' } & Its)
  /** Cloudflare, or another app's address, is busy. */
  | { at: 'busy' }
  | { at: 'sign-in'; page: string }
  | { at: 'remove'; names: AddressLeft[] }
  | { at: 'choose'; its: AddressApp }
  | { at: 'cannot'; why: string }
  | { at: 'left'; names: AddressLeft[] }
  | { at: 'begin'; its: AddressApp }

export function screenOf(page: AddressPage, app: string): Screen {
  if (page.broken !== null) return { at: 'broken', why: page.broken }
  const its = page.apps.find((a) => a.app === app)
  const address = its?.address ?? null
  const names = leftOf(page, app)
  if (its === undefined && names.length === 0) return { at: 'missing' }
  const { job, signIn } = page
  const moves = movesFor(page, app)
  if (moves !== null) return { at: 'making', job: moves }
  if (job?.copy != null) return { at: 'copy', names: job.copy }
  if (its !== undefined && address?.open && !address.again) return { at: 'open', its, address }
  if ((job !== null && !job.over) || signIn.is === 'used') return { at: 'busy' }
  if (signIn.is === 'going' && signIn.page !== null) return { at: 'sign-in', page: signIn.page }
  // A name that is closed can go without its computer, and without the app.
  if (names.length > 0 && address === null)
    return { at: signIn.is === 'in' ? 'remove' : 'left', names }
  if (its === undefined) return { at: 'missing' }
  if (its.cannot !== null) return { at: 'cannot', why: its.cannot }
  // It starts again when it hears its name, and what was begun goes on.
  if (!its.runs && address === null) return { at: 'cannot', why: `${its.name} does not run yet.` }
  if (signIn.is === 'in') return { at: 'choose', its }
  if (!page.offered) return { at: 'cannot', why: 'This home cannot sign in with Cloudflare yet.' }
  return { at: 'begin', its }
}

/** Something is on its way, so it is asked again soon. */
export const soon = (page: AddressPage | null): boolean =>
  page !== null &&
  ((page.job !== null && !page.job.over) || page.signIn.is === 'going' || page.signIn.is === 'used')
