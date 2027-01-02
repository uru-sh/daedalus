import type { AppLibrary, AppsDisk } from '../../host/controller/generated'
import { bytes } from '../../lib/format'

// What people bring to an app (photos, films) lives in a folder of its own, its library: where it
// goes, where it is, and what is left of it once its app is gone. What a disk has and why one
// cannot be used is the computer's own word (agent/src/node/containers/disks.rs): nothing here
// works out a limit.

/** A disk by its ID; null is the one the computer's apps are on by themselves. */
export type Picked = string | null

/** The folders nobody brought anything to yet: what is there stays where it is. */
const anew = (brings: readonly string[], libraries: readonly AppLibrary[]): string[] =>
  brings.filter((folder) => !libraries.some((l) => l.folder === folder))

/** There is something to choose. With one disk, or where the computer does not say which it has,
 * nothing is asked. */
export const asksWhere = (
  brings: readonly string[],
  disks: readonly AppsDisk[] | null,
  libraries: readonly AppLibrary[],
): boolean => (disks?.length ?? 0) > 1 && anew(brings, libraries).length > 0

/** What is chosen before anybody chose: what was said last, if that can still be. */
export const pickedOf = (
  disks: readonly AppsDisk[] | null,
  last: Readonly<Record<string, string>> = {},
): Picked => {
  const was = Object.values(last)[0] ?? null
  return disks?.some((d) => d.id === was && d.why === null) === true ? was : null
}

/** What is sent with the app: one answer for every folder it was asked of; none when it was not. */
export const disksSent = (
  brings: readonly string[],
  disks: readonly AppsDisk[] | null,
  libraries: readonly AppLibrary[],
  picked: Picked,
): { disks?: Record<string, string | null> } =>
  asksWhere(brings, disks, libraries)
    ? { disks: Object.fromEntries(anew(brings, libraries).map((f) => [f, picked])) }
    : {}

/** A computer calls its first disk "This computer's own disk": elsewhere that is another one. */
export const diskName = ({ id, name }: Pick<AppsDisk, 'id' | 'name'>, on?: string): string =>
  id === null && on !== undefined ? 'Its own disk' : name

/** Where it is, to end a sentence. A Mac says "on this Mac" of itself: elsewhere it has a name. */
export const placeOf = ({ place }: Pick<AppLibrary, 'place'>, on?: string): string =>
  on === undefined ? place : place.replace(/^on this Mac\b/, () => `on ${on}`)

/** "On Ana's Mac, in Daedalus's own room." */
export const asSentence = (words: string): string =>
  `${words.charAt(0).toUpperCase()}${words.slice(1).replace(/\.$/, '')}.`

/** Its room in a few words, and whether that needs a look. */
export const roomOf = (l: AppLibrary): { words: string; tone: 'ok' | 'low' | 'bad' } =>
  l.away
    ? { words: 'Its disk is not connected', tone: 'bad' }
    : {
        words: l.free === null ? 'Room not known' : `${bytes(l.free)} left`,
        tone: l.room === 'enough' ? 'ok' : l.room === 'last' ? 'bad' : 'low',
      }

/** Said after a number that needs a look. */
export const SHORT = { enough: null, low: 'Running low.', last: 'Nearly full.' } as const

/** What a disk that is away means for its app. */
export const waitsFor = (l: AppLibrary): string =>
  `${l.name} waits for it, and starts by itself once it is connected. Nothing was deleted.`

/** Before an app is deleted with its data: what people brought to it is no part of that. */
export const staysWhere = (
  name: string,
  libraries: readonly AppLibrary[],
  on?: string,
): string | null =>
  libraries.length === 0
    ? null
    : `What you brought to ${name} stays, ${libraries.map((l) => placeOf(l, on)).join(' and ')}.`
