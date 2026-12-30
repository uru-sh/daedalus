import { useState } from 'react'
import { live } from '../../components/live'
import { useModules } from '../../components/tab-status'
import { Button } from '../../components/ui/button'
import { cn } from '../../lib/cn'
import type { DeliveryRead, MailRelay } from '../../lib/dashboard/mail-relay'
import { num, since } from '../../lib/format'
import { allPages, placeOf } from '../../lib/places'
import { fetchModuleBoards } from '../../server/modules'
import { ALL, All, Open, Part } from '../part'
import { Line, Lines, Words } from './bits'

// What watches the home and where it tells somebody, read from the page that keeps it.

/** The pages that watch the home stand together on the map: each by the end of its key. */
export const watching = (end: string): string =>
  placeOf('/computers/home/health')[1].pages.find((p) => p.endsWith(`/${end}`)) ?? ''
export const ALERTS_PAGE = watching('alerts')
const [module = '', tab = ''] = ALERTS_PAGE.split('/')

/** What its page reads, as far as it is shown here. */
type Told = DeliveryRead & {
  rules: number | null
  watches: { name: string; state: string; paused: boolean }[]
  mail: MailRelay
}
export const useWatched = live(
  async () => (await fetchModuleBoards({ data: { module, tab } })).data as unknown as Told,
  60_000,
)

const FEW = 10
type Watch = Told['watches'][number]
const RANK: Partial<Record<string, number>> = { firing: 0, pending: 1 }
const rank = (w: Watch) => (w.paused ? 2 : (RANK[w.state] ?? 2))
const said = (w: Watch): string =>
  w.paused
    ? 'Turned off'
    : w.state === 'firing'
      ? 'On'
      : w.state === 'pending'
        ? 'Waiting to be sure'
        : 'Quiet'

/** Every rule by its name, what is on first. */
export function Watched() {
  const { value, failed } = useWatched()
  const [all, setAll] = useState(false)
  const rows = [...(value?.watches ?? [])].sort((a, b) => rank(a) - rank(b))
  const cut = rows.length > FEW + 2
  const shown = cut && !all ? rows.slice(0, FEW) : rows
  return (
    <Part
      title="What it watches"
      place="home/problems#What it watches"
      {...(cut
        ? {
            aside: (
              <button
                type="button"
                aria-expanded={all}
                className={ALL}
                onClick={() => setAll(!all)}
              >
                {all ? 'Fewer' : `All ${num(rows.length)}`}
              </button>
            ),
          }
        : {})}
    >
      <div className="mt-2 grid min-h-8 grid-cols-[minmax(0,1fr)_auto] items-center text-muted-foreground text-note">
        <span>What</span>
        <span>Now</span>
      </div>
      <ul aria-label="What it watches" className="m-0 list-none border-line border-b p-0 text-ui">
        {value === null &&
          !failed &&
          [0, 1, 2, 3, 4].map((i) => (
            <li key={i} className={WATCH}>
              <Open w={180} h={12} />
              <Open w={36} h={12} />
            </li>
          ))}
        {rows.length === 0 && (value !== null || failed) && (
          <li className={cn(WATCH, 'text-muted-foreground')}>
            {value === null || value.rules === null
              ? 'What it watches could not be read now.'
              : 'It watches nothing yet.'}
          </li>
        )}
        {shown.map((w, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: two rules may share a name.
          <li key={`${w.name} ${String(i)}`} className={WATCH}>
            <span className="min-w-0 [overflow-wrap:anywhere]">{w.name}</span>
            <span
              className={cn(
                rank(w) < 2 && 'font-medium text-bad',
                w.paused && 'text-muted-foreground',
              )}
            >
              {said(w)}
            </span>
          </li>
        ))}
      </ul>
      {cut && !all && (
        <Button variant="outline" className="mt-4" onClick={() => setAll(true)}>
          {`Show the other ${num(rows.length - FEW)}`}
        </Button>
      )}
    </Part>
  )
}
const WATCH =
  'grid min-h-11 grid-cols-[minmax(0,1fr)_auto] items-center gap-x-5 border-line border-t py-1.5'

/** The mail an alert goes to, when the last one left, and how many did. */
export function Where() {
  const { value } = useWatched()
  const change = allPages(useModules()).find((p) => p.key === 'settings:accounts')
  const mail = value?.mail
  if (mail === undefined) return null
  const sent = mail.sent30d
  const failures = mail.failed30d ?? 0
  return (
    <Part
      title="Where it tells you"
      place="home/problems#Where it tells you"
      {...(change === undefined ? {} : { aside: <All to={change.to}>Change</All> })}
    >
      <Lines label="Where it tells you">
        <Line name="Mail to">{mail.identity?.alertTo ?? 'Nobody yet'}</Line>
        <Line name="Last one" bad={mail.failing}>
          {mail.failing
            ? 'Did not leave'
            : mail.lastSend === null
              ? 'None in 30 days'
              : since(mail.lastSend.agoSeconds)}
        </Line>
        <Line name="In 30 days">
          {sent === null
            ? 'Not known'
            : `${num(sent)} sent${failures > 0 ? `, ${num(failures)} failed` : ''}`}
        </Line>
        {mail.failing && (
          <Words>No mail can leave to say so. Look at the account the mail goes through.</Words>
        )}
      </Lines>
    </Part>
  )
}
