import type { Beside } from '../../host/controller/generated'
import { bytes } from '../../lib/format'
import { LocalTime } from '../ago'
import { Code, Setting } from '../device/kit'

// An app of a Mac with two folders (agent/src/os/brought.rs): the one it works with, and one from
// another version of Daedalus, which nobody reads and nobody deletes. Which of them is the right
// one only a person knows, so the page says how to change, and changes nothing by itself.

const DAY: Intl.DateTimeFormatOptions = { day: 'numeric', month: 'long', year: 'numeric' }

export function SecondFolders({
  beside,
  names,
  on = 'this Mac',
}: {
  beside: readonly Beside[]
  /** The apps that are here: an app that is gone has only its ID. */
  names: readonly { id: string; name: string }[]
  /** The computer's name, where it is not this one. */
  on?: string
}) {
  const apps = [...new Set(beside.map((b) => b.app))]
  return (
    <div data-second-folders>
      {apps.map((app) => {
        const name = names.find((a) => a.id === app)?.name ?? app
        const its = beside.filter((b) => b.app === app).sort((a, b) => b.at - a.at)
        return (
          <Setting
            key={app}
            name={name}
            what={
              <>
                {its.map((b) => (
                  <span key={b.at} className="block">
                    {bytes(b.size)}, last changed on <LocalTime at={b.at * 1000} opts={DAY} />.
                  </span>
                ))}
                <span className="mt-2 block">
                  {`To open ${name} with ${its.length > 1 ? 'the newest of these' : 'it'}, run this in Terminal on ${on}. The folder it has now is kept in the same way.`}
                </span>
              </>
            }
            below={
              <div className="mt-2">
                <Code copy>{`sudo daedalus-agent containers other ${app}`}</Code>
              </div>
            }
          />
        )
      })}
    </div>
  )
}
