import type { Hour } from './scene.ts'

const MINUTE = 60_000

/** The hour of the picture. Dawn is 40 minutes before the sun rises to 2 hours after, dusk one hour
 * before it sets to 40 minutes after. On a dark page it is always night; on a light one the night
 * is shown as dusk, since a black sky on white paper reads as a hole. */
export function hourOf(
  now: Date,
  sun: { rise: Date; set: Date },
  dark: boolean,
  wrong = false,
): Hour {
  if (wrong) return dark ? 'stormnight' : 'storm'
  if (dark) return 'night'
  const from = (at: Date, minutes: number) => now.getTime() >= at.getTime() + minutes * MINUTE
  if (from(sun.set, -60)) return 'dusk'
  if (from(sun.rise, 120)) return 'day'
  return from(sun.rise, -40) ? 'dawn' : 'dusk'
}

/** What the picture says to somebody who does not see it. */
export function words(computers: { name: string; on: boolean }[], lamp = true) {
  const each = computers.map(({ name, on }) => `${name} is ${on ? 'on' : 'off'}`).join(', ')
  const home = lamp ? '' : ' The lighthouse is dark: something needs you.'
  return `A lighthouse at the mouth of a river, and a house with a window for each computer: ${each}.${home}`
}
