import { useState } from 'react'
import { Button } from '../../components/ui/button'
import { num } from '../../lib/format'
import { homeComputer } from '../../lib/home-computer'
import { RESTART_BACK, RESTART_WATCH, useRestart } from '../../modules/system/view/use-restart'
import { Ask } from '../ask'
import { long } from './facts'

type Costs = { containers: number | null; uptimeSeconds: number | null }
type Restart = ReturnType<typeof useRestart>

/** The button alone. What comes of it is said by `RestartSays`, where there is room for it. */
export function RestartButton({
  of,
  containers,
  uptimeSeconds,
  size = 'default',
}: Costs & { of: Restart; size?: 'default' | 'sm' }) {
  const [open, setOpen] = useState(false)
  return (
    <>
      <Button variant="outline" size={size} disabled={of.away} onClick={() => setOpen(true)}>
        {of.away ? 'Restarting' : 'Restart'}
      </Button>
      <Ask
        open={open}
        title={`Restart ${homeComputer()}?`}
        act="Restart"
        onAct={() => {
          setOpen(false)
          of.go()
        }}
        onClose={() => setOpen(false)}
      >
        <p className="m-0">
          Everything on it stops for a couple of minutes.{' '}
          <b className="font-medium text-foreground">Names stop working in the whole house</b>: they
          are answered here, so no phone or computer finds an address until it is back.
        </p>
        <p className="m-0 mt-2.5">
          {containers === null ? 'Every app stops' : `All ${num(containers)} containers stop`} and
          start again.
          {uptimeSeconds !== null && ` It has been on for ${long(uptimeSeconds)}.`}
        </p>
      </Ask>
    </>
  )
}

/** How far a restart is, or why it did not begin. Nothing while nobody asked. */
export function RestartSays({ of }: { of: Restart }) {
  if (of.phase === 'idle') return null
  const said = of.away
    ? [of.says, RESTART_WATCH]
    : of.phase === 'back'
      ? [RESTART_BACK]
      : ['It did not restart.', of.refusal]
  return (
    <div
      role={of.phase === 'refused' ? 'alert' : 'status'}
      className="mb-7 border-line border-y py-3.5 text-ui"
    >
      <p className={of.phase === 'refused' ? 'm-0 text-bad' : 'm-0 font-medium'}>{said[0]}</p>
      {said[1] !== undefined && <p className="m-0 mt-0.5 text-muted-foreground">{said[1]}</p>}
    </div>
  )
}

/** Both in one place, on the page about the system. */
export function AskRestart(costs: Costs) {
  const of = useRestart()
  return (
    <div>
      <RestartSays of={of} />
      <RestartButton of={of} {...costs} />
    </div>
  )
}
