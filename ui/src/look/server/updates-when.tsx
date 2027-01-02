import { useNow } from '../../components/poll'
import { useManyEvents } from '../../components/server/reads'
import { ofHome } from '../../components/server/to'
import { CheckNow } from '../../components/updates/state'
import type { Happened } from '../../host/controller/generated'
import { called } from '../../lib/called'
import { num } from '../../lib/format'
import { whenOf } from '../../lib/home'
import { FailedPart } from '../failed'
import { All, Part } from '../part'
import { HALVES, type Known, Knowns } from './bits'

// Under the list: how updates go here, and how the last ones went.

export function UpdatesFoot({ checkedAt }: { checkedAt: string | null }) {
  return (
    <div className={`${HALVES} mt-10 max-rail:mt-[30px]`}>
      <Part title="When they run" place="system/updates#When they run">
        <Knowns
          rows={[
            { k: 'By themselves', v: 'Never. You press' },
            { k: 'Looks for new ones', v: 'Once a day' },
            { k: 'Several at once', v: 'Start together, go back together' },
            { k: 'If one does not start after', v: 'The old version comes back' },
          ]}
        />
      </Part>
      <Last checkedAt={checkedAt} />
    </div>
  )
}

const LAST = 3
function Last({ checkedAt }: { checkedAt: string | null }) {
  const { value, failed } = useManyEvents()
  const now = useNow(false) ?? Date.now()
  const runs = value?.events.filter((e) => e.kind === 'update').slice(0, LAST) ?? []
  const at = checkedAt === null ? Number.NaN : new Date(checkedAt).getTime() / 1000
  const rows: Known[] = [
    ...(value === null && !failed
      ? [0, 1, 2].map((i) => ({ id: `soon ${String(i)}`, k: 'An update', v: null }))
      : runs.map((e) => ({
          id: `${String(e.at)} ${e.about[0]?.name ?? ''}`,
          k: whenOf(e.at, now),
          v: wentOf(e),
          bad: e.went === 'failed',
        }))),
    ...(value !== null && runs.length === 0
      ? [{ k: 'Updates', v: 'None was made yet' } satisfies Known]
      : []),
    { k: 'Looked for new ones', v: Number.isNaN(at) ? 'Never' : whenOf(at, now) },
  ]
  return (
    <Part
      title="Last time"
      place="system/updates#Last time"
      aside={
        <>
          <CheckNow at={checkedAt} />
          <All to={ofHome('updated')}>All of it</All>
        </>
      }
    >
      {failed && value === null ? (
        <FailedPart
          why="What was updated was not read. The list above is right."
          again={() => void useManyEvents.again()}
        />
      ) : (
        <Knowns rows={rows} />
      )}
    </Part>
  )
}

function wentOf(e: Happened): string {
  const names = e.about.map((a) => called(a.name))
  const who =
    names.length === 0
      ? 'The system'
      : names.length < 3
        ? names.join(' and ')
        : `${num(names.length)} apps`
  if (e.went === 'done') return `${who} updated`
  if (e.went === 'going') return `${who}, going on`
  if (e.went === 'failed') return `${who}: the old version is back`
  return `${who}, ${e.went === 'stopped' ? 'stopped' : 'not known'}`
}
