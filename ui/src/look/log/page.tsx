import { Link } from '@tanstack/react-router'
import { ChevronLeftIcon } from 'lucide-react'
import { type ReactNode, useState } from 'react'
import type { Look } from '../../components/log/reader'
import { clockAt } from '../../components/log/times'
import { LogView } from '../../components/log/view'
import { useWho } from '../../components/log/who'
import { Crumbs, PageHead } from '../../components/page'
import { PartsBlock, PartsPage } from '../../components/parts'
import { WayUp } from '../../components/place-head'
import { MadeOf } from '../../components/server/made-of'
import { useModules } from '../../components/tab-status'
import { Button } from '../../components/ui/button'
import { num } from '../../lib/format'
import { ownerTo } from '../../lib/home'
import type { LogRange, LogSource, Stream } from '../../lib/log-source'
import { Open } from '../part'
import { useTiles } from '../reads'
import type { Tally } from './view'

// The log of the whole home, or of one thing in it with the way back to that thing.

const BACK: Record<LogRange, string> = {
  '15m': 'in the last 15 minutes',
  '1h': 'in the last hour',
  '24h': 'in the last day',
  '7d': 'in the last 7 days',
  '30d': 'in the last 30 days',
}

export function LookLogs({
  source,
  look,
  onLook,
  onSource,
  pick,
}: {
  source: LogSource
  look: Look
  onLook: (look: Partial<Look>) => void
  onSource: (source: Stream) => void
  pick: ReactNode
}) {
  const modules = useModules()
  const [live, setLive] = useState(false)
  const [tally, setTally] = useState<Tally | null>(null)
  const { owner, name } = useWho()(source)
  const { tiles } = useTiles(modules)
  const home = 'home' in source
  const to = ownerTo(owner, modules)
  const href = tiles?.find((t) => t.owner.id === owner?.id)?.href ?? null
  const { total = null, errors = null } = tally ?? {}
  const time =
    look.between === null
      ? BACK[look.range]
      : `from ${clockAt(look.between[0])} to ${clockAt(look.between[1])}`
  return (
    <PartsPage key={JSON.stringify(source)}>
      {home ? (
        <WayUp at={{ kind: 'page', key: '/logs' }} />
      ) : (
        <Crumbs>
          {to === null || owner === null ? (
            <Link to="/logs" activeProps={{}}>
              <ChevronLeftIcon aria-hidden="true" />
              All logs
            </Link>
          ) : (
            <Link {...to} activeProps={{}}>
              <ChevronLeftIcon aria-hidden="true" />
              {owner.name}
            </Link>
          )}
        </Crumbs>
      )}
      <PageHead
        title={home ? 'Logs' : `Logs of ${name}`}
        aside={
          href === null || owner === null ? undefined : (
            <Button asChild variant="outline" className="max-rail:w-full">
              <a href={href} target="_blank" rel="noreferrer">{`Open ${owner.name}`}</a>
            </Button>
          )
        }
      >
        {tally === null ? (
          <Open w={220} h={12} className="my-[5px]" />
        ) : total === null ? (
          `What was written ${time}, the newest first.`
        ) : (
          <span>
            {`${total === 0 ? 'No' : num(total)} ${total === 1 ? 'line' : 'lines'} ${time}.`}
            {look.levels.length === 0 && errors !== null && errors > 0 && (
              <b className="font-medium text-bad">
                {` ${num(errors)} ${errors === 1 ? 'error' : 'errors'}.`}
              </b>
            )}
          </span>
        )}
      </PageHead>
      <LogView
        source={source}
        look={look}
        onLook={onLook}
        live={live}
        onLive={setLive}
        onSource={onSource}
        onTally={setTally}
        pick={pick}
      />
      <MadeOf of="logs" />
      <PartsBlock />
    </PartsPage>
  )
}
