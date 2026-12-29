// What a start of a root verb answers.

export type FlowRefusal<C extends string> = { ok: false; code: C; reason: string }

/**
 * lib/result.ts's shape, flat: the started run's `id` and the flow's own
 * fields on success, a `code` beside the `reason` on failure. Flat because a
 * machine caller branches on `code` (the MCP tool prefixes it to the refusal;
 * the buttons show only the reason) — see lib/result.ts for why that is not a
 * nested `reason.code`.
 * `busy` is a run already under way, and every verb can answer it;
 * `unavailable` is a start that could not be asked (no controller, no helper).
 */
export type FlowOutcome<T extends object, C extends string = never> =
  | ({ ok: true; id: string } & T)
  | FlowRefusal<C | 'busy' | 'unavailable'>
