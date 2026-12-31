import type { Hour } from './scene.ts'

// The hour of the picture from a time zone and the date alone: nobody is asked where they live. A zone
// has a main city (zones.json, from the public list of time zones), and a city has its sun. It may be
// an hour off in a wide zone. The picture gives a mood, not the time.

/** The middle of a zone's main city: latitude and longitude. */
export type City = readonly [number, number]

type Sun = 'never' | 'always' | { rise: number; set: number }

/** Minutes after midnight on the clock. `ahead`: minutes the clock is before UTC, `day`: of the year. */
export function sunOf([lat, lon]: City, ahead: number, day: number): Sun {
  const deg = Math.PI / 180
  const g = ((2 * Math.PI) / 365) * (day - 0.5)
  const { cos, sin } = Math
  const late =
    229.18 *
    (0.000075 +
      0.001868 * cos(g) -
      0.032077 * sin(g) -
      0.014615 * cos(2 * g) -
      0.040849 * sin(2 * g))
  const high =
    0.006918 -
    0.399912 * cos(g) +
    0.070257 * sin(g) -
    0.006758 * cos(2 * g) +
    0.000907 * sin(2 * g) -
    0.002697 * cos(3 * g) +
    0.00148 * sin(3 * g)
  const c = (cos(90.833 * deg) - sin(lat * deg) * sin(high)) / (cos(lat * deg) * cos(high))
  if (c > 1) return 'never'
  if (c < -1) return 'always'
  const half = (Math.acos(c) / deg) * 4
  const noon = 720 - 4 * lon - late + ahead
  return { rise: noon - half, set: noon + half }
}

/** The hour outside. Two parts never cross: on a short day dawn ends and dusk begins at noon. */
export function outside(minutes: number, sun: Sun): Hour {
  if (sun === 'never') return minutes >= 600 && minutes < 840 ? 'dusk' : 'night'
  if (sun === 'always') return 'day'
  const { rise, set } = sun
  const noon = (rise + set) / 2
  // Works across midnight: far west in a zone the sun sets after it.
  const in_ = (from: number, to: number) => (((minutes - from) % 1440) + 1440) % 1440 < to - from
  if (in_(rise - 40, Math.min(rise + 120, noon))) return 'dawn'
  if (in_(Math.max(set - 60, noon), set + 40)) return 'dusk'
  return in_(rise, set) ? 'day' : 'night'
}

/** What a clock in `zone` shows, how far it is before UTC and the day of its year. */
function clock(now: Date, zone: string) {
  const at: Record<string, number> = {}
  for (const { type, value } of new Intl.DateTimeFormat('en-GB', {
    timeZone: zone,
    hourCycle: 'h23',
    year: 'numeric',
    month: 'numeric',
    day: 'numeric',
    hour: 'numeric',
    minute: 'numeric',
  }).formatToParts(now))
    at[type] = Number(value)
  const { year = 0, month = 1, day = 1, hour = 0, minute = 0 } = at
  return {
    minutes: hour * 60 + minute,
    ahead: Math.round((Date.UTC(year, month - 1, day, hour, minute) - now.getTime()) / 60_000),
    day: Math.round((Date.UTC(year, month - 1, day) - Date.UTC(year, 0, 1)) / 86_400_000) + 1,
  }
}

/** The hour of the picture in `zone`; `city` is its entry of zones.json. One without a city (UTC) has
 * its sun from 06:30 to 18:30. On a dark page it is always night; on a light one the night is shown as
 * dusk, since a black sky on white paper reads as a hole. */
export function hourIn(
  now: Date,
  zone: string,
  city: City | undefined,
  dark: boolean,
  wrong = false,
): Hour {
  if (wrong) return dark ? 'stormnight' : 'storm'
  if (dark) return 'night'
  const { minutes, ahead, day } = clock(now, zone)
  const hour = outside(minutes, city ? sunOf(city, ahead, day) : { rise: 390, set: 1110 })
  return hour === 'night' ? 'dusk' : hour
}

/** What the picture says to somebody who does not see it. */
export function words(computers: { name: string; on: boolean }[], lamp = true) {
  const each = computers.map(({ name, on }) => `${name} is ${on ? 'on' : 'off'}`).join(', ')
  const home = lamp ? '' : ' The lighthouse is dark: something needs you.'
  return `A lighthouse at the mouth of a river, and a house with a window for each computer: ${each}.${home}`
}
