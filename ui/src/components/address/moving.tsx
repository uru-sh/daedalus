import type { AddressJob } from '../../host/controller/generated'
import { cn } from '../../lib/cn'
import { copyFn } from '../../server/address'
import { SureButton } from '../sure-button'
import { Button } from '../ui/button'
import { Check } from '../ui/signs'
import { useAction } from '../use-action'
import { ACTS, Say, Under, Why } from './parts'
import type { Has } from './use-addresses'
import { STEPS, stepSays } from './words'

/** What is done now, step by step. It goes on without this page. */
export function Making({ job, name }: { job: AddressJob; name: string }) {
  const steps = job.step === 'removing' ? [job.step] : STEPS
  const now = steps.indexOf(job.step)
  return (
    <>
      <ol className="m-0 flex list-none flex-col gap-3 p-0" data-step={job.step}>
        {steps.map((step, i) => (
          <li
            key={step}
            aria-current={i === now ? 'step' : undefined}
            className={cn(
              'flex min-h-6 items-center gap-3 text-state',
              i !== now && 'text-muted-foreground',
            )}
          >
            <span className="grid size-5 flex-none place-items-center">
              {i < now ? (
                <Check aria-label="Done" />
              ) : (
                <i
                  aria-hidden="true"
                  className={cn(
                    'size-2 rounded-full',
                    i === now
                      ? 'animate-pulse bg-foreground motion-reduce:animate-none'
                      : 'bg-faint',
                  )}
                />
              )}
            </span>
            {stepSays(step, name)}
          </li>
        ))}
      </ol>
      <p role="status" className="sr-only">
        {stepSays(job.step, name)}
      </p>
      <Say quiet>You can leave this page. It goes on by itself.</Say>
    </>
  )
}

/** This home came back from a copy, and only a person knows whether the first one still runs. */
export function FirstHome({ names, load }: { names: string[]; load: Has['load'] }) {
  const { run, busy, error, what } = useAction()
  const say = (lives: boolean) =>
    run(() => copyFn({ data: { lives } }), {
      invalidate: false,
      onDone: load,
      what: lives ? 'lives' : 'gone',
    })
  return (
    <Under title="Does your first home still run?" place="Copy of a home">
      <Say>
        This home came back from a copy. Both would use the same names, so the first one would lose
        {names.length === 0 ? ' its way in from the internet.' : ':'}
      </Say>
      {names.length > 0 && (
        <ul className="m-0 flex list-none flex-col gap-1 p-0">
          {names.map((n) => (
            <li key={n}>
              <code>{n}</code>
            </li>
          ))}
        </ul>
      )}
      <Say quiet>Nothing was changed yet.</Say>
      <div className={ACTS}>
        <Button disabled={busy} onClick={() => say(true)}>
          {busy && what === 'lives' ? 'One moment' : 'It still runs'}
        </Button>
        <SureButton
          label="It is gone"
          working="One moment"
          size="default"
          variant="outline"
          busy={busy && what === 'gone'}
          disabled={busy}
          ask="This home then takes its place, and what is listed here is taken away when you go on."
          onSure={() => say(false)}
        />
      </div>
      <Say quiet>If it still runs, its names stay with it, and this home makes its own.</Say>
      <Why>{error}</Why>
    </Under>
  )
}
