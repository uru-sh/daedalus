// The one way a function here says "this did not work" without throwing.
//
// Two mechanisms, and the choice between them is the whole convention:
//
//   throw — the caller has nothing useful to do about it. Bad input, a
//           missing row, a bridge that would not take the write. The error
//           boundary or the server function's 500 is the handler.
//   Result — the failure is an ANSWER: something the caller must render,
//           branch on, or hand back to whoever asked. A refusal is data, so
//           it gets a place in the type rather than a stack trace.
//
// One shared union rather than hand-declared copies, because copies drift
// (`{ok, message}`, `{present, error}`, an `{ok: boolean}` that does not
// narrow) and a reviewer should be able to answer "how does this codebase
// report failure?" once.
//
// `E` is a type parameter because a reason is not always a sentence: an HTTP
// read keeps the status it failed with, and a Pocket ID call keeps the status
// a 404 is told apart by.
//
// host/flow.ts `FlowOutcome` deliberately does NOT use this type: its failure
// carries a `code` the caller BRANCHES on rather than shows, and a nested
// `reason.code` would read worse than a flat one. It extends this shape: the
// same `ok` discriminant and a `reason` on failure.

export type Result<T, E = string> = { ok: true; value: T } | { ok: false; reason: E }
