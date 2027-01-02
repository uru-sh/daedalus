import { useRouter } from '@tanstack/react-router'
import { SecondFolders } from '../files/beside'
import { FIRST, LeftBehind } from '../files/left'
import { AppsRoom, hasRoom } from '../files/room'
import { keepsHome } from '../this-computer/words'
import { Details } from './kit'
import type { View } from './view'

// The files people brought to the apps of one computer, on its own pages (../files).

const nameOf = (v: View): { on?: string } => (v.here === null ? { on: v.d.node.name } : {})

/** With its storage: each disk its apps can have. */
export function AppsRoomHere({ v }: { v: View }) {
  const c = v.d.status?.containers ?? null
  if (c?.on !== true || c.disks === null || !hasRoom(c.disks, c.libraries)) return null
  return (
    <div>
      <Details
        title="Room for apps"
        place="device/machine#Room for apps"
        note="What you bring to an app is on one of these."
      >
        <AppsRoom disks={c.disks} libraries={c.libraries} {...nameOf(v)} />
      </Details>
    </div>
  )
}

/** With its work: what stayed of apps that are gone. */
export function AppsLeft({ v }: { v: View }) {
  const router = useRouter()
  const left = (v.d.status?.containers?.libraries ?? []).filter((l) => l.left)
  if (left.length === 0) return null
  const own = v.here !== null && keepsHome(v.here.c)
  return (
    <Details
      title="What removed apps left"
      place="device/work#Left"
      note="You brought it, so it stays until you delete it."
    >
      <LeftBehind
        libraries={left}
        computer={own ? FIRST : v.d.node.id}
        path={own ? '/' : `/computers/${v.d.node.id}?tab=work`}
        {...nameOf(v)}
        onAsked={() => router.invalidate()}
      />
    </Details>
  )
}

/** Beside it: an app that has a second folder, which it does not use. */
export function AppsBeside({ v }: { v: View }) {
  const c = v.d.status?.containers
  if (c === undefined || c === null || c.beside.length === 0) return null
  return (
    <Details title="A second folder" place="device/work#Beside" note="Kept, and not used.">
      <SecondFolders beside={c.beside} names={c.apps} {...nameOf(v)} />
    </Details>
  )
}
