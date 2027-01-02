import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { Inside } from '../../components/place-head'
import { versionsOf, versionWords } from '../../components/service/changed'
import type { Asked } from '../../components/service/health'
import { useHealth } from '../../components/service/health'
import { useScene } from '../../components/service/now-picture'
import { type At, serviceTo } from '../../components/shell/open'
import { Button } from '../../components/ui/button'
import type { Owner, Run, ServiceCopies } from '../../host/controller/generated'
import type { ModuleSwitch, ModuleWeb } from '../../lib/module-switch'
import type { Service } from '../../lib/services'
import type { UpdatesData } from '../../modules/system/data/updates'
import { LookServiceHead } from './head'
import { LookServiceOverview, type Says } from './overview'

/** Longer than this it would push its neighbour out: the name is the title already. */
const SHORT = 18

/** The first page of a service: its head, its tabs, and what is under them. */
export function LookServicePage({
  s,
  at,
  owner,
  sw,
  state,
  asked,
  runs,
  copies,
  web,
  updates,
  refused,
  notYet,
  own,
}: {
  s: Service
  at: At
  owner: Owner
  sw: ModuleSwitch | null
  state: Says
  asked: Asked
  runs: readonly Run[] | null
  copies: ServiceCopies | null
  web: readonly ModuleWeb[]
  updates: UpdatesData | null
  /** The versions could not be read. */
  refused: boolean
  /** What it needs before it can work. */
  notYet: readonly string[]
  own: ReactNode
}) {
  const health = useHealth(asked)
  // A module of many has one scene, and it is the one of what it is named for.
  const scene = useScene(s.runs === undefined || s.runs.includes(s.id) ? owner : null)
  const first = web[0]
  const opens = first !== undefined && sw?.running === true
  const main = updates === null ? undefined : versionsOf(updates, asked.containers)[0]
  const words = main === undefined ? null : versionWords(main, asked.containers)
  return (
    <LookServiceHead
      at={at}
      id={s.id}
      name={s.name}
      line={s.line}
      wrong={state?.bad === true ? <span className="text-bad">{state.says}</span> : null}
      opens={first !== undefined}
      actions={
        <>
          {words?.newer === true && (
            <Button asChild variant="outline">
              <Link {...serviceTo(s.id, 'changed')} activeProps={{}}>
                {words.next === null ? 'See the update' : `Update to ${words.next}`}
              </Link>
            </Button>
          )}
          {opens && (
            <Button asChild>
              <a
                href={`https://${first.hostname}`}
                target="_blank"
                rel="noreferrer"
                title={first.hostname}
              >
                {s.name.length > SHORT ? 'Open it' : `Open ${s.name}`}
              </a>
            </Button>
          )}
        </>
      }
    >
      <Inside at={at} />
      {notYet.map((says) => (
        <p key={says} className="m-0 mb-7 max-w-[44rem] border-line border-y py-3 text-ui">
          {says}
        </p>
      ))}
      <LookServiceOverview
        s={s}
        owner={owner}
        asked={asked}
        health={health}
        state={state}
        runs={runs}
        copies={copies}
        web={web}
        updates={updates}
        refused={refused}
        scene={scene}
        own={own}
      />
    </LookServiceHead>
  )
}
