import { Link, useRouter } from '@tanstack/react-router'
import { cn } from '../../../lib/cn'
import { SETUP_STEPS, type SetupProgress } from '../../../lib/setup-progress'
import { usePoll } from '../../poll'
import { Button } from '../../ui/button'
import { useAction } from '../../use-action'
import { buildTo, retrySetup } from '../build-words'

const FAILED: Record<NonNullable<SetupProgress['failed']>['what'], string> = {
  register: 'Could not be set up',
  build: 'Could not be built',
  apply: 'Did not start',
}
const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1)

/** How far a new app is: its four steps on one line, which fills with gold as they pass. */
export function LookSetup({ name, setup }: { name: string; setup: SetupProgress }) {
  const router = useRouter()
  const retry = useAction()
  usePoll(() => router.invalidate(), 5_000, setup.failed === null)
  const at = SETUP_STEPS.indexOf(setup.step)
  const { failed } = setup
  return (
    <section aria-live="polite" data-place="app#setup" className="mb-10 text-ui">
      <ol className="m-0 grid list-none grid-cols-4 gap-2 p-0">
        {SETUP_STEPS.map((s, i) => {
          const broke = i === at && failed !== null
          return (
            <li
              key={s}
              aria-current={i === at ? 'step' : undefined}
              className={cn(
                'border-t-2 pt-2',
                broke ? 'border-bad' : i <= at ? 'border-gold' : 'border-line',
                broke
                  ? 'font-medium text-bad'
                  : i === at
                    ? 'font-medium text-foreground'
                    : 'text-muted-foreground',
              )}
            >
              {broke ? FAILED[failed.what] : capital(s)}
            </li>
          )
        })}
      </ol>
      {failed !== null && <p className="m-0 mt-4 [overflow-wrap:anywhere]">{failed.detail}</p>}
      {setup.note !== null && <p className="m-0 mt-2 text-muted-foreground">{setup.note}</p>}
      {(failed !== null || setup.buildId !== null) && (
        <div className="mt-4 flex flex-wrap items-center gap-2.5">
          {failed !== null && (
            <Button
              type="button"
              disabled={retry.busy}
              onClick={() => retry.run(() => retrySetup(name))}
            >
              {retry.busy ? 'Trying again' : 'Try again'}
            </Button>
          )}
          {setup.buildId !== null && (
            <Button asChild variant="outline">
              <Link {...buildTo(name, setup.buildId)}>See its build</Link>
            </Button>
          )}
        </div>
      )}
      {retry.error !== null && (
        <p role="alert" className="m-0 mt-2 text-bad">
          {retry.error}
        </p>
      )}
    </section>
  )
}
