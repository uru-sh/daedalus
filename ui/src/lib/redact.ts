import { ESCAPES, MARK, SHAPES } from '../host/controller/generated/redact'

// What this page shows or saves without knowing who wrote it: a caught error,
// a report. The server cleans what it sends; this is for the rest, with the
// server's own list of what a credential looks like (agent/redact).

const escapes = new RegExp(ESCAPES, 'g')
const shapes = SHAPES.map(([pattern, flags]) => new RegExp(pattern, flags))

/** Terminal escapes go first: a colour code inside a token would end its shape early. */
export function redactSecrets(text: string): string {
  return shapes.reduce((out, shape) => out.replace(shape, `$1${MARK}$2`), text.replace(escapes, ''))
}

/**
 * How long a message may be. Long enough for a decoder path plus its
 * complaint, short enough that a stack or a log dump cannot become the page.
 */
const MAX = 300

/**
 * A caught `unknown`, as a sentence a person may be shown. Prefer it to
 * `e.message`, which neither redacts nor caps.
 *
 * First line only: a stack trace is noise around the sentence that matters.
 */
export function errorText(e: unknown): string {
  const raw = e instanceof Error ? e.message : String(e)
  return redactSecrets(raw.split('\n')[0] ?? '').slice(0, MAX)
}
