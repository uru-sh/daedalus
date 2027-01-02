import { type ReactNode, useState } from 'react'
import { Button } from '../../components/ui/button'
import { Ask } from '../ask'

/** Moves a game server to another version, once the question of what that costs is answered. */
export function MoveButton({
  game,
  to,
  label,
  running,
  onGo,
  children,
}: {
  game: string
  to: string
  label: string
  running: boolean
  onGo: () => void
  /** What it costs, and what cannot be undone. */
  children: ReactNode
}) {
  const [open, setOpen] = useState(false)
  return (
    <>
      <Button
        type="button"
        size="sm"
        variant="outline"
        disabled={running}
        onClick={() => setOpen(true)}
      >
        {running ? 'Updating' : label}
      </Button>
      <Ask
        open={open}
        title={`Update ${game} to ${to}?`}
        act="Update"
        mild
        onAct={() => {
          setOpen(false)
          onGo()
        }}
        onClose={() => setOpen(false)}
      >
        <div className="flex flex-col gap-2.5 [&_strong]:font-medium [&_strong]:text-foreground">
          {children}
        </div>
      </Ask>
    </>
  )
}
