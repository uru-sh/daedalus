import type { AppPlaces } from '../../host/controller/generated'
import { OutIcon } from '../out-icon'
import { TextField } from '../settings/parts'
import { Textarea } from '../ui/textarea'

/** Fields for what the app needs from a person. It goes to its computer alone. */
export function Entered({
  at: { asks, computers },
  typed,
  onType,
  kept = [],
}: {
  at: AppPlaces
  typed: Record<string, string>
  onType: (next: Record<string, string>) => void
  /** Those its computer has already. */
  kept?: readonly string[]
}) {
  if (asks.length === 0) return null
  const all = computers.flatMap((c) => c.questions)
  const labels = (ids: readonly string[]) =>
    ids.map((id) => all.find((q) => q.id === id)?.label ?? id).join(', ')
  return (
    <div className="mb-4 grid gap-3">
      {asks.map((a) => {
        const label = a.variable ?? `${a.id}, a line for each: NAME=value`
        const value = typed[a.id] ?? ''
        const type = (v: string) => onType({ ...typed, [a.id]: v })
        const hint = (
          <>
            {a.text ?? (a.required ? 'It does not run without it.' : 'It also runs without it.')}
            {a.questions.length > 0 && ` Only for: ${labels(a.questions)}.`}
            {kept.includes(a.id) && ' It has one already.'}
            {a.url !== null && (
              <>
                {' '}
                <a href={a.url} target="_blank" rel="noreferrer noopener">
                  Where to get it <OutIcon />
                </a>
              </>
            )}
          </>
        )
        return a.variable === null ? (
          <div key={a.id} className="flex flex-col gap-1.5 text-left">
            <label htmlFor={`entered-${a.id}`} className="font-semibold text-ui">
              {label}
            </label>
            <Textarea
              id={`entered-${a.id}`}
              value={value}
              spellCheck={false}
              autoComplete="off"
              onChange={(e) => type(e.target.value)}
            />
            <span className="text-muted-foreground text-note">{hint}</span>
          </div>
        ) : (
          <TextField
            key={a.id}
            label={label}
            type="password"
            autoComplete="off"
            value={value}
            onValue={type}
            hint={hint}
          />
        )
      })}
    </div>
  )
}
