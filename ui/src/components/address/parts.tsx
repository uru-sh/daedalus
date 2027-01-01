import type { ReactNode } from 'react'
import type { AddressPage } from '../../host/controller/generated'
import { cn } from '../../lib/cn'
import { either } from '../../look/on'
import { readFn, signInFn, signOutFn } from '../../server/address'
import { ERROR_NOTE } from '../settings/shared'
import { Alert, AlertDescription } from '../ui/alert'
import { Button } from '../ui/button'
import { useAction } from '../use-action'
import type { Has } from './use-addresses'

// What the screens of an address share: a sentence, a heading, why it stopped, and its buttons.

export const TEXT = 'm-0 max-w-[60ch] text-pretty text-body [overflow-wrap:anywhere]'
export const QUIET = `${TEXT} text-muted-foreground`
export const ACTS = 'flex flex-wrap items-center gap-2.5 max-rail:[&>*]:flex-1'

export const Say = ({ children, quiet = false }: { children: ReactNode; quiet?: boolean }) => (
  <p className={quiet ? QUIET : TEXT}>{children}</p>
)

export const Under = ({
  title,
  place,
  children,
}: {
  title: string
  place: string
  children: ReactNode
}) => (
  <section
    data-place={`address#${place}`}
    className={cn('flex flex-col gap-4 border-t pt-6', either('border-border', 'border-line'))}
  >
    <h2 className="m-0 text-section">{title}</h2>
    {children}
  </section>
)

export const Why = ({ children }: { children: string | null }) =>
  children === null ? null : (
    <p role="alert" className={cn(ERROR_NOTE, 'max-w-[60ch] text-ui [overflow-wrap:anywhere]')}>
      {children}
    </p>
  )

/** How the last try ended, and a sign-in that Cloudflare may still hold open. */
export function Before({ page, load }: { page: AddressPage; load: Has['load'] }) {
  const { run, busy, error } = useAction()
  const { signIn, job } = page
  // A name that is taken is said at its field.
  const stopped = job?.over && !job.taken ? job.error : null
  const gone = job?.over && job.step === 'removing' && job.error === null && job.copy === null
  return (
    <>
      {gone && (
        <p role="status" className={TEXT}>
          The name is gone from Cloudflare.
        </p>
      )}
      <Why>{signIn.error ?? stopped}</Why>
      {signIn.mayBeOpen !== null && (
        <Alert variant="warning">
          <AlertDescription>
            <p className="m-0">{signIn.mayBeOpen}</p>
            <span className="mt-2.5 flex flex-wrap gap-2">
              <Button asChild size="sm" variant="outline">
                <a
                  href="https://dash.cloudflare.com/profile"
                  target="_blank"
                  rel="noreferrer"
                >
                  Look at Cloudflare
                </a>
              </Button>
              <Button
                size="sm"
                variant="outline"
                disabled={busy}
                onClick={() => run(() => readFn(), { invalidate: false, onDone: load })}
              >
                I have seen to it
              </Button>
            </span>
            <Why>{error}</Why>
          </AlertDescription>
        </Alert>
      )}
    </>
  )
}

/** Begins a sign-in. Its page at Cloudflare is then a link, which the browser opens itself. */
export function SignIn({ load, children }: { load: Has['load']; children: string }) {
  const { run, busy, error } = useAction()
  return (
    <>
      <Button
        disabled={busy}
        onClick={() => run(() => signInFn(), { invalidate: false, onDone: load })}
      >
        {busy ? 'One moment' : children}
      </Button>
      <Why>{error}</Why>
    </>
  )
}

/** Forgets the sign-in, at Cloudflare too. */
export function Forget({ load, children }: { load: Has['load']; children: string }) {
  const { run, busy, error } = useAction()
  return (
    <>
      <Button
        variant="outline"
        disabled={busy}
        onClick={() => run(() => signOutFn(), { invalidate: false, onDone: load })}
      >
        {busy ? 'One moment' : children}
      </Button>
      <Why>{error}</Why>
    </>
  )
}

export const CONNECTED =
  'Connected. Daedalus may make tunnels and names in this account. It forgets this sign-in when you are done.'
