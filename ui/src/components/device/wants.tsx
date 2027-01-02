import { Link } from '@tanstack/react-router'
import { cn } from '../../lib/cn'
import type { Machine } from '../../lib/dashboard/machines'
import { NOTE } from '../../look/computers/bits'
import { ComputerPicture, kindOf } from '../../look/dots'
import { either, LOOK } from '../../look/on'
import { Button } from '../ui/button'
import { spaced } from './manage/digits'
import { DevicePhoto } from './photo'

/** A computer at the door: seen here first, let in on its own page. */
export function Wants({ m }: { m: Machine }) {
  const p = m.pending
  if (p === null) return null
  return (
    <section
      className={either('mb-11 flex flex-wrap items-center gap-5 rounded-2xl bg-raised p-5', NOTE)}
      data-place="computers#Wants to join"
    >
      {LOOK ? (
        <ComputerPicture kind={kindOf(p.os ?? '')} size={2} />
      ) : (
        <DevicePhoto os={p.os ?? ''} className="size-16" />
      )}
      <div className="min-w-48 flex-1">
        <h2 className={cn('m-0', either('text-detail', 'text-section'))}>
          {p.hostname ?? 'A computer'} wants to join
        </h2>
        <p className="m-0 text-body text-muted-foreground">
          {p.pairing_code === null ? (
            'Compare its key with the one it shows.'
          ) : (
            <>
              Its screen should show{' '}
              <b className="font-semibold text-foreground tabular-nums">{spaced(p.pairing_code)}</b>
            </>
          )}
        </p>
      </div>
      <Button asChild>
        <Link to="/computers/manage">Look and approve</Link>
      </Button>
    </section>
  )
}
