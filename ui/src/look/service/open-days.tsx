import type { useHealth } from '../../components/service/health'
import { Days } from '../../components/viz'
import type { HealthDay } from '../../host/controller/generated'
import { dayOf } from '../../lib/home'
import { Axis } from '../happened/bits'
import { Open, Part } from '../part'

const WENT = { fine: 'ok', short: 'warn', long: 'bad', unknown: 'none' } as const

/** "6 minutes", "1 h 12 min". */
export const minutes = (m: number): string =>
  m < 60
    ? `${String(m)} ${m === 1 ? 'minute' : 'minutes'}`
    : `${String(Math.floor(m / 60))} h ${String(m % 60)} min`

/** Never rounded up to all of it. */
export function shareOf(days: readonly HealthDay[]): string | null {
  const known = days.filter((d) => d.down !== null)
  if (known.length === 0) return null
  const down = known.reduce((n, d) => n + (d.down ?? 0), 0)
  const share = 100 * (1 - down / (known.length * 1440))
  return down === 0 ? '100%' : `${(Math.floor(share * 100) / 100).toFixed(2)}%`
}

function saysOf(days: readonly HealthDay[]): string {
  const bad = days.filter((d) => (d.down ?? 0) > 0)
  if (days.every((d) => d.down === null)) return 'Not measured yet.'
  if (bad.length === 0) return 'It was never down.'
  const all = minutes(bad.reduce((n, d) => n + (d.down ?? 0), 0))
  return `Down on ${bad.length === 1 ? 'one day' : `${String(bad.length)} days`}, for ${all}.`
}

/** How much of the last month it answered: a mark for each day, and what was wrong in words. */
export function OpenDays({
  health,
  place,
  each = false,
}: {
  health: ReturnType<typeof useHealth>
  place: string
  /** With a line for every day it was down. */
  each?: boolean
}) {
  const { value, failed } = health
  const now = Date.now()
  if (value !== null && value.days.length === 0) return null
  const share = value === null ? null : shareOf(value.days)
  const bad = value?.days.filter((d) => (d.down ?? 0) > 0) ?? []
  return (
    <Part
      title="Open in the last 30 days"
      place={place}
      {...(share === null ? {} : { aside: share })}
    >
      <div className="mt-3">
        {value === null ? (
          failed ? (
            <p className="m-0 text-muted-foreground text-ui">This could not be read.</p>
          ) : (
            <Open w="100%" h={24} />
          )
        ) : (
          <Days
            days={value.days.map((d) => ({
              label: dayOf(d.at, now),
              state: WENT[d.went],
              note:
                d.down === null
                  ? 'not measured'
                  : d.down === 0
                    ? 'no outage'
                    : `down ${minutes(d.down)}`,
            }))}
          />
        )}
        {each && value !== null && <Axis at={[dayOf(value.days[0]?.at ?? 0, now), 'Today']} />}
        {each && bad.length > 0 ? (
          <ul className="m-0 mt-3 list-none p-0 text-ui">
            {[...bad].reverse().map((d) => (
              <li
                key={d.at}
                className="flex min-h-10 items-center justify-between gap-3 border-line border-t py-1.5 max-rail:min-h-[46px]"
              >
                <span>{dayOf(d.at, now)}</span>
                <span className="text-muted-foreground">{`Down for ${minutes(d.down ?? 0)}`}</span>
              </li>
            ))}
          </ul>
        ) : (
          <p className="m-0 mt-2 min-h-[18px] text-muted-foreground text-note">
            {value === null ? '' : saysOf(value.days)}
          </p>
        )}
      </div>
    </Part>
  )
}
