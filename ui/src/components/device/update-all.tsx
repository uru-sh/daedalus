import { called, updateAllOf } from '../../lib/agent/updates'
import type { Machine } from '../../lib/dashboard/machines'
import { errorText } from '../../lib/redact'
import { saveNodePolicyFn } from '../../server/nodes'
import { Button } from '../ui/button'
import { useAction } from '../use-action'
import { Wrong } from './kit'

/** One press for every computer that waits for its new version, and what came of it. */
export function UpdateAll({ machines }: { machines: readonly Machine[] }) {
  const { run, busy, error, notice } = useAction()
  const all = updateAllOf(machines)
  return (
    <>
      {all !== null && (
        <div className="flex flex-wrap items-center gap-3">
          <Button
            variant="outline"
            disabled={busy}
            onClick={() =>
              run(
                async () => {
                  for (const t of all.targets)
                    await saveNodePolicyFn({
                      data: { id: t.id, set: { agentPin: all.version }, unset: [] },
                    }).catch((e: unknown) => {
                      throw new Error(`${t.name} was not asked. ${errorText(e)}`)
                    })
                },
                { notice: `Asked ${all.targets.map((t) => t.name).join(', ')}.` },
              )
            }
          >
            {busy
              ? 'Asking them'
              : `Update all to ${called(all.version, ...machines.map((m) => m.status))}`}
          </Button>
          <span className="text-ui text-muted-foreground">
            {all.targets.map((t) => t.name).join(', ')}
          </span>
        </div>
      )}
      {error !== null && <Wrong>{error}</Wrong>}
      {notice !== null && <p className="m-0 text-ui text-muted-foreground">{notice}</p>}
    </>
  )
}
