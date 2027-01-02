import { useRouter } from '@tanstack/react-router'
import { useId, useState } from 'react'
import { TypedConfirm } from '../../../components/armed-confirm'
import { usePolledStatus } from '../../../components/status'
import { EMPTY, FOOT, MONO, NOTE } from '../../../components/tokens'
import { Alert, AlertDescription, AlertTitle } from '../../../components/ui/alert'
import { Button } from '../../../components/ui/button'
import { Board, Chip, type Tone } from '../../../components/viz'
import type { VersionUpdateStatus } from '../../../host/update-status'
import { cn } from '../../../lib/cn'
import { MoveButton } from '../../../look/catalog/move'
import { NOTED } from '../../../look/catalog/quiet'
import { either, LOOK } from '../../../look/on'
import { fetchVersionUpdateStatus, requestVersionUpdateFn } from '../../../server/versions'
import type { MinecraftUpdate, VersionOption } from '../data/minecraft-update'
import { CONFIRM, OPTION, OPTION_ON, OPTIONS, VersionProgress } from './version-progress'

// Moving the server's game version, from its own tab.
//
// The page reads Mojang (what the clients are on), Paper (what this server
// can run, and on which channel) and the host's version-update bridge. The
// button is behind two kinds of friction, each only when it applies: a newer
// GAME converts the world one way, and a build short of STABLE is one Paper
// itself warns about. Either asks for the version typed before it arms —
// the same "make the interruption deliberate" idiom as a ceremony image.

const GAME = 'Minecraft'

const CHANNEL_TONE: Record<string, Tone> = {
  RECOMMENDED: 'ok',
  STABLE: 'ok',
  BETA: NOTED,
  ALPHA: 'bad',
}

/** What cannot be undone, and what Paper itself warns about. */
function Costs({ chosen, version }: { chosen: VersionOption; version: string | null }) {
  return (
    <>
      {chosen.newGame && (
        <p className="m-0 text-ui">
          <strong>One way.</strong> {chosen.version} converts the world the first time it starts,
          and {version} cannot open it afterwards. The world is copied first: if the server does not
          come back on {chosen.version}, the world and the settings go back by themselves. After
          that, the copy is the only way back.
        </p>
      )}
      {chosen.preRelease && (
        <p className={either('m-0 mt-1.5 text-ui', 'm-0 text-ui')}>
          <strong>
            Paper marks build {chosen.build} {chosen.channel.toLowerCase()}.
          </strong>{' '}
          Paper's own warning is that builds short of stable can corrupt worlds and break plugins.
        </p>
      )}
    </>
  )
}

export function VersionBoard({
  version,
  latest,
  players,
  update,
  initialStatus,
}: {
  version: string | null
  latest: string | null
  players: number | null
  update: MinecraftUpdate
  initialStatus: VersionUpdateStatus
}) {
  const router = useRouter()
  const radioName = useId()
  const [picked, setPicked] = useState<string | null>(null)
  const [typed, setTyped] = useState('')
  const { status, running, refusal, start } = usePolledStatus({
    initial: initialStatus,
    fetch: () => fetchVersionUpdateStatus(),
    onSettle: () => void router.invalidate(),
  })

  const key = (o: VersionOption) => `${o.version}#${o.build}`
  const chosen = update.options.find((o) => key(o) === picked) ?? update.options[0] ?? null
  const needsConfirm = chosen !== null && (chosen.preRelease || chosen.newGame)
  const armed = chosen !== null && (!needsConfirm || typed.trim() === chosen.version)
  const pf = update.paperForLatest
  const label = chosen === null ? '' : `Update to ${chosen.version} build ${chosen.build}`
  const online =
    players !== null && players > 0
      ? `${String(players)} online now. The restart disconnects them.`
      : 'Nobody is online.'
  const go = (to: VersionOption) =>
    start(async () => {
      const r = await requestVersionUpdateFn({
        data: { target: 'minecraft', values: { version: to.version, build: to.build } },
      })
      return r.ok ? { ok: true, value: r.id } : { ok: false, reason: r.reason }
    })

  return (
    <Board title="Game version" span={12}>
      {update.mojangAhead && latest !== null && (
        <Alert variant="warning">
          <AlertTitle>
            {GAME} {latest} is out, and this server runs {version}. Players on {latest} cannot join.
          </AlertTitle>
          <AlertDescription>
            <p className="m-0">
              {pf.stable !== null
                ? `Paper has a stable build for ${latest} (#${pf.stable}), so the server can move now.`
                : pf.newest !== null
                  ? `Paper for ${latest} is ${pf.newest.channel.toLowerCase()} only so far (newest build #${pf.newest.build}); there is no stable build yet.`
                  : `Paper has no build for ${latest} yet.`}{' '}
              Until the server moves, pick {version} in the launcher: Installations › New
              installation › version {version}.
            </p>
          </AlertDescription>
        </Alert>
      )}

      {update.options.length === 0 ? (
        <p className={EMPTY}>
          Nothing newer to move to. Paper has no newer build of {version} and no build of a newer
          game.
        </p>
      ) : (
        // One choice out of several: real radios, each option a label that
        // carries chips and a date a segmented control has no room for.
        <fieldset className={OPTIONS}>
          <legend className="sr-only">Version to move to</legend>
          {update.options.map((o, i) => (
            <label
              key={key(o)}
              className={cn(
                OPTION,
                'max-rail:flex-wrap',
                'has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-primary-dim',
                chosen !== null && key(o) === key(chosen) && OPTION_ON,
                running && 'cursor-not-allowed opacity-45',
              )}
            >
              <input
                type="radio"
                name={radioName}
                className="sr-only"
                checked={chosen !== null && key(o) === key(chosen)}
                disabled={running}
                onChange={() => {
                  setPicked(key(o))
                  setTyped('')
                }}
              />
              <span className={cn(MONO, 'whitespace-nowrap text-foreground text-ui')}>
                {o.version}
              </span>
              <span className={cn(MONO, 'whitespace-nowrap text-note text-subdued')}>
                build {o.build}
              </span>
              <Chip tone={CHANNEL_TONE[o.channel] ?? 'muted'}>
                {o.channel.charAt(0) + o.channel.slice(1).toLowerCase()}
              </Chip>
              {o.newGame && <Chip tone="info">New game</Chip>}
              {i === 0 && !o.preRelease && <Chip tone="ok">Recommended</Chip>}
              <span className={cn(NOTE, 'ml-auto whitespace-nowrap')}>{o.date}</span>
            </label>
          ))}
        </fieldset>
      )}

      {chosen !== null && (
        <div className="flex flex-col gap-2">
          {needsConfirm && !LOOK && (
            <div className={CONFIRM}>
              <Costs chosen={chosen} version={version} />
              <TypedConfirm
                name={chosen.version}
                value={typed}
                disabled={running}
                onChange={setTyped}
                className="mt-2.5"
              />
            </div>
          )}
          <div className="flex flex-wrap items-center gap-2.5">
            {LOOK ? (
              <MoveButton
                game={GAME}
                to={`${chosen.version} build ${chosen.build}`}
                label={label}
                running={running}
                onGo={() => go(chosen)}
              >
                <p className="m-0">{online}</p>
                <Costs chosen={chosen} version={version} />
              </MoveButton>
            ) : (
              <Button
                type="button"
                size="sm"
                disabled={running || !armed}
                onClick={() => go(chosen)}
              >
                {running ? 'Updating' : label}
              </Button>
            )}
            <span className={NOTE}>{online}</span>
          </div>
        </div>
      )}

      <VersionProgress target="minecraft" status={status} running={running} refusal={refusal} />

      <p className={FOOT}>
        An update counts as done only when the game itself answers with the new version. Mojang's
        release decides who can join; Paper's channel decides how much it has been tested.
      </p>
    </Board>
  )
}
