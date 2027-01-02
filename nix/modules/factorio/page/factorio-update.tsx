import { usePolledStatus } from '@daedalus/ui/components/status'
import { EMPTY, FOOT, MONO, NOTE } from '@daedalus/ui/components/tokens'
import { Board, Chip } from '@daedalus/ui/components/viz'
import type { VersionUpdateStatus } from '@daedalus/ui/host/update-status'
import { cn } from '@daedalus/ui/lib/cn'
import { MoveButton } from '@daedalus/ui/look/catalog/move'
import type { FactorioOption } from '@daedalus/ui/modules/gaming/data/factorio'
import {
  OPTION,
  OPTION_ON,
  OPTIONS,
  VersionProgress,
} from '@daedalus/ui/modules/gaming/view/version-progress'
import { fetchVersionUpdateStatus, requestVersionUpdateFn } from '@daedalus/ui/server/versions'
import { useRouter } from '@tanstack/react-router'
import { useId, useState } from 'react'

// Moving the server's Factorio version, from its own tab.
//
// Every move asks for the version typed before it arms, unlike Minecraft's
// same-game build bumps: each Factorio release is a new game version, so it
// turns away every client not on it, and the first load converts a save for
// good. The update itself never starts a game — ofsm idles until someone
// starts one from the manager, and that is the moment a save converts.

/** Who is turned away, and what cannot be undone. */
function Costs({ to, installed }: { to: string; installed: string | null }) {
  const from = installed ?? 'the old version'
  return (
    <>
      <p className="m-0 text-ui">
        <strong>Clients must match.</strong> A Factorio client joins only a server on its own
        version, so anyone still on {from} is turned away until their game updates.
      </p>
      <p className="m-0 text-ui">
        <strong>One way for saves.</strong> The update does not start a game. The first time {to}{' '}
        loads a save it converts it, and {from} cannot open it afterwards.
      </p>
    </>
  )
}

export function FactorioVersionBoard({
  installed,
  options,
  gameRunning,
  initialStatus,
}: {
  installed: string | null
  options: FactorioOption[]
  /** From the server's own log; null when the log could not say. */
  gameRunning: boolean | null
  initialStatus: VersionUpdateStatus
}) {
  const router = useRouter()
  const radioName = useId()
  const [picked, setPicked] = useState<string | null>(null)
  const { status, running, refusal, start } = usePolledStatus({
    initial: initialStatus,
    fetch: () => fetchVersionUpdateStatus(),
    onSettle: () => void router.invalidate(),
  })

  const chosen = options.find((o) => o.version === picked) ?? options[0] ?? null
  const game =
    gameRunning === true
      ? 'A game is running. The restart stops it, after saving once more.'
      : gameRunning === false
        ? 'No game is running.'
        : 'Whether a game is running is not known.'
  const go = (version: string) =>
    start(async () => {
      const r = await requestVersionUpdateFn({ data: { target: 'factorio', values: { version } } })
      return r.ok ? { ok: true, value: r.id } : { ok: false, reason: r.reason }
    })

  return (
    <Board
      title="Game version"
      span={12}
      aside={
        <span className={NOTE}>
          Runs <span className={MONO}>{installed ?? 'not known'}</span>
        </span>
      }
    >
      {options.length === 0 ? (
        <p className={EMPTY}>
          Nothing newer to move to: this server is on the newest stable version.
        </p>
      ) : (
        <fieldset className={OPTIONS}>
          <legend className="sr-only">Version to move to</legend>
          {options.map((o) => (
            <label
              key={o.version}
              className={cn(
                OPTION,
                'has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-primary-dim',
                chosen?.version === o.version && OPTION_ON,
                running && 'cursor-not-allowed opacity-45',
              )}
            >
              <input
                type="radio"
                name={radioName}
                className="sr-only"
                checked={chosen?.version === o.version}
                disabled={running}
                onChange={() => {
                  setPicked(o.version)
                }}
              />
              <span className={cn(MONO, 'text-ui text-foreground')}>{o.version}</span>
              <Chip tone="ok">Stable</Chip>
            </label>
          ))}
        </fieldset>
      )}

      {chosen !== null && (
        <div className="flex flex-col gap-2">
          
          <div className="flex flex-wrap items-center gap-2.5">
            <MoveButton
                game="Factorio"
                to={chosen.version}
                label={`Update to ${chosen.version}`}
                running={running}
                onGo={() => go(chosen.version)}
              >
                <p className="m-0">{game}</p>
                <Costs to={chosen.version} installed={installed} />
              </MoveButton>
            <span className={NOTE}>{game}</span>
          </div>
        </div>
      )}

      <VersionProgress target="factorio" status={status} running={running} refusal={refusal} />

      <p className={FOOT}>
        An update counts as done only when the game says it is the new version and its manager
        answers.
      </p>
    </Board>
  )
}
