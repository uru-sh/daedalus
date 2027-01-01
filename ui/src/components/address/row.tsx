import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { cn } from '../../lib/cn'
import { OutIcon } from '../out-icon'
import { Button } from '../ui/button'
import { CloseIt, CloseSaid, LastVisit, useClose } from './close'
import type { Has } from './use-addresses'
import { bare, standsOf, stepSays } from './words'

const QUIET = 'm-0 text-muted-foreground text-ui [overflow-wrap:anywhere]'

/** Whether and how an app is open to the internet: a line on the app's page and on its computer's. */
export function AddressRow({
  has,
  app,
  name,
  className,
}: {
  has: Has
  app: string
  name: string
  className?: string
}) {
  const stands = standsOf(has.page, app)
  const close = useClose(app, has.load)
  const row = (words: ReactNode, sub: ReactNode, to: string, closes: string | null = null) => (
    <div className={cn('text-ui', className)} data-address={stands.is}>
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <div className="min-w-0 flex-[1_1_14rem]">
          <p className="m-0">{words}</p>
          {sub}
        </div>
        <div className="flex flex-none flex-wrap gap-2">
          <Button asChild size="sm" variant="outline">
            <Link to="/address/$app" params={{ app }} aria-label={`${to}: ${name} on the internet`}>
              {to}
            </Link>
          </Button>
          {closes !== null && <CloseIt close={close} label={closes} />}
        </div>
      </div>
      <CloseSaid close={close} />
    </div>
  )
  switch (stands.is) {
    case 'nothing':
      return <CloseSaid close={close} />
    case 'none':
      return row('Address on the internet: none', null, 'Give it one')
    case 'moves':
      return row(stepSays(stands.job.step, name), null, 'Look')
    case 'left':
      return row(
        'Closed.',
        stands.names.map((l) => (
          <p key={l.name} className={QUIET}>{`The name ${l.name} is still in Cloudflare.`}</p>
        )),
        'Remove it',
      )
    case 'cut':
      return row(
        'Closed to the internet',
        <p className={QUIET}>{`${bare(stands.address.address)} is not finished.`}</p>,
        'Go on',
        'Give it up',
      )
    case 'open': {
      const { address, last, problem } = stands.address
      return row(
        <>
          Open to the internet · only with a key · <LastVisit at={last} />
        </>,
        <>
          <p className={QUIET}>
            <a href={address} target="_blank" rel="noreferrer">
              {bare(address)} <OutIcon />
            </a>
          </p>
          {problem !== null && <p className="m-0 text-danger-ink text-ui">{problem}</p>}
        </>,
        'Phones and key',
        'Close it now',
      )
    }
  }
}
