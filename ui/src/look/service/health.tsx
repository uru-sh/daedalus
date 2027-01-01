import type { ReactNode } from 'react'
import { Ago } from '../../components/ago'
import type { useHealth } from '../../components/service/health'
import { PartOf } from '../../components/service/parts'
import { Trend } from '../../components/viz'
import type { HealthDays, Run, ServiceCopies } from '../../host/controller/generated'
import { timeOf } from '../../lib/home'
import { Axis, Line, Lines, Two } from '../happened/bits'
import { Open, Part } from '../part'
import { LookMadeOf } from './made-of'
import { OpenDays } from './open-days'

type Chart = {
  key: keyof HealthDays['hours']
  title: string
  say: (n: number) => string
}

/** How a service was: thirty days, a day of figures, what it is made of, and its copies beside them. */
export function LookHealth({
  asked,
  health,
  charts,
  runs,
  copies,
  copyRows,
  says,
  children,
}: {
  /** Whether anything asks it if it is up. */
  asked: boolean
  health: ReturnType<typeof useHealth>
  charts: readonly Chart[]
  runs: readonly Run[] | null
  copies: ServiceCopies | null
  /** What it keeps, and where each of it is copied. */
  copyRows: readonly { key: string; name: string; says: string; title: string }[]
  says: (words: string) => string
  /** What only this service says of its health. */
  children?: ReactNode
}) {
  const restarts = (runs ?? []).reduce((n, r) => n + r.restarts, 0)
  return (
    <PartOf value="all">
      <Two
        beside={
          <>
            <Part title="In short" place="service/health#in-short">
              <Lines label="In short">
                {copies !== null && (
                  <Line name="Last copy">
                    {copies.lastAt === null ? (
                      <span title={copies.says}>Not copied</span>
                    ) : (
                      <Ago at={copies.lastAt * 1000} />
                    )}
                  </Line>
                )}
                {runs !== null && runs.length > 0 && (
                  <Line name="Started again by itself">
                    {restarts === 0
                      ? 'Never'
                      : restarts === 1
                        ? 'Once'
                        : `${String(restarts)} times`}
                  </Line>
                )}
                <Line name="Asked if it is up">
                  {asked ? 'Every 15 seconds' : 'No, it has no page'}
                </Line>
              </Lines>
            </Part>
            {copyRows.length > 0 && (
              <Part title="Copies" place="service/health#copies">
                <ul className="m-0 mt-3 list-none p-0 text-ui">
                  {copyRows.map((c) => (
                    <li key={c.key} title={c.title} className="border-line border-t py-2.5">
                      {c.name}
                      <span className="block text-muted-foreground text-note">{c.says}</span>
                    </li>
                  ))}
                </ul>
              </Part>
            )}
          </>
        }
      >
        {asked && <OpenDays health={health} place="service/health#days" each />}
        <Charts health={health} charts={charts} />
        <LookMadeOf runs={runs} says={says} />
        <div className="@container/page empty:hidden">{children}</div>
      </Two>
    </PartOf>
  )
}

const AXIS = ['24 hours ago', 'Now']

function Charts({
  health: { value, failed },
  charts,
}: {
  health: ReturnType<typeof useHealth>
  charts: readonly Chart[]
}) {
  const GRID = 'grid grid-cols-2 gap-x-10 gap-y-9 max-rail:grid-cols-1'
  if (value === null)
    return failed ? (
      <p className="m-0 border-line border-t py-3 text-muted-foreground text-ui">
        The figures of this day could not be read.
      </p>
    ) : (
      <div className={GRID}>
        {charts.map((c) => (
          <Part key={c.key} title={c.title} place="service/health#figures">
            <Open w="100%" h={80} className="mt-3" />
          </Part>
        ))}
      </div>
    )
  const shown = charts.flatMap((c) => {
    const all = value.hours[c.key] ?? []
    const read = all.flatMap((n, i) => (n === null ? [] : [{ n, ago: 1 - i / (all.length - 1) }]))
    return read.length > 1 ? [{ ...c, read, line: read.map((r) => r.n) }] : []
  })
  if (shown.length === 0) return null
  const now = Date.now() / 1000
  return (
    <div className={GRID}>
      {shown.map((c) => (
        <Part
          key={c.key}
          title={c.title}
          place="service/health#figures"
          aside={`Most ${c.say(Math.max(...c.line))}`}
        >
          <p className="m-0 mt-2 mb-3 font-light text-[28px] leading-8 tracking-[-0.03em] tabular-nums">
            {c.say(c.line.at(-1) ?? 0)}
          </p>
          <Trend
            values={c.line}
            height={72}
            say={(n, i) => `${timeOf(now - (c.read[i]?.ago ?? 0) * 86_400)}: ${c.say(n)}`}
          />
          <Axis at={AXIS} />
        </Part>
      ))}
    </div>
  )
}
