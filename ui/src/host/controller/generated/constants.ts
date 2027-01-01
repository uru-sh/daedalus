// Generated from agent/src (src/ts.rs). Do not edit: change the Rust type,
// then run ./dev fix agent-generated.

/** The agent release this engine builds (Cargo.toml); the box's controller runs it, with the build's `+<id>`, once the engine is applied. */
export const AGENT_VERSION = '0.52.0'

/** The last release in the old words that moves a computer to its new name; null until there is one. A computer under the old name is asked for nothing after it (controller/roster/bridge.rs). */
export const BRIDGE: string | null = null

/** The port a lemonade answers on unless its policy names another (providers/lemonade.rs). */
export const LEMONADE_DEFAULT_PORT = 13305

/** The release people see (agent/names/names.json); `AGENT_VERSION` is the build updates compare. */
export const RELEASE = '0.5.5'

/** The engine's repository, `owner/name` on GitHub. */
export const REPO = 'uru-sh/daedalus'

/** Where the engine's site is. */
export const SITE = 'daedalus.toscanini.me'
