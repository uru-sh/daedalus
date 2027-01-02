import type { Duty } from '../../../host/controller/generated'
import type { LivesWhere as Where } from '../../../lib/operation-types'
import { Mark } from '../../../look/mark'
import { either, LOOK } from '../../../look/on'
import { Group, Nothing, Setting, Wrong } from '../kit'
import { besides, noteOf } from './lives'

// Every computer, and what lives there: each app is on one of them.

export function LivesWhere({ where, duties }: { where: Where | null; duties: readonly Duty[] }) {
  return (
    <Group
      title="What lives where"
      place="computers/roles#What lives where"
      note="Each app and its data are on one computer."
    >
      {where === null && <Nothing>Your home does not say now where its apps are.</Nothing>}
      {where?.problem != null && <Wrong>{where.problem}</Wrong>}
      {where?.computers.map((c) => (
        <Setting
          key={c.id ?? ''}
          name={c.name}
          what={besides(c, duties)}
          below={
            c.apps.length > 0 && (
              <ul className="m-0 mt-3 grid list-none grid-cols-[repeat(auto-fill,minmax(10rem,1fr))] gap-x-6 gap-y-1.5 p-0">
                {c.apps.map((a) => {
                  const note = noteOf(a)
                  return (
                    <li
                      key={a.app}
                      className={either('min-w-0', 'flex min-w-0 items-start gap-2.5')}
                    >
                      {LOOK && <Mark id={a.app} name={a.name} size={20} />}
                      <span className="block min-w-0">
                        <span
                          className={either('block truncate text-body', 'block truncate text-ui')}
                        >
                          {a.name}
                        </span>
                        {note !== null && (
                          <span className="block text-note text-muted-foreground">{note}</span>
                        )}
                      </span>
                    </li>
                  )
                })}
              </ul>
            )
          }
        />
      ))}
    </Group>
  )
}
