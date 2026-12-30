# The agent, and the controller inside it

One Rust program for every computer; the one that keeps the home also runs the controller.
How it behaves is [README.md](README.md); each module's header holds its protocol.

## Traps

- **Losing every key in `RELEASE_PUBLIC_KEYS` strands every installed agent** on its version. One is
  a spare kept offline.
- The agent cannot go back by being asked: only its own probation does. The way out of a bad
  release is a newer one.
- **A Mac's identifiers are fixed for good** (`macService` in `names/names.json` and its kin): macOS
  ties what a person allowed to them.
- **A tunnel under a closed window can stall.** smoltcp ignores the ACK of a segment that comes
  while our receive window is closed. Whoever stops reading until its own write is done waits for
  `TCP_TIMEOUT`: read while you write.
- Claude needs a terminal to resume a session. With pipes it falls back to `--print` and ends.
- GitHub gives no jobs to a runner release about two months old: the pin has to move.
- What needs a real computer (the service, the power request, the app, `install`, launchd, ConPTY)
  is only compiled for each system by the checks. `./dev prove --by-hand` is for the rest.
- A `.md` file under a crate's `src/` is part of the server's build. Write next to the crate instead.
- **An older agent refuses a record with a word it does not know**, and then looks after no app. What
  only a newer one says of the apps goes in the second file (`Beside` in
  `src/node/containers/state.rs`), unless an older one must not start anything meanwhile.
- **An app that says it needs no internet does not start where `ip` (iproute2) is missing**, and says so.
  The Mac's small Linux has it from the image after `mac-linux-v3` on.
- Model servers have a page of their own: [the Lemonade folder](../nix/providers/lemonade/AGENTS.md).

## Decided

- **Three words, never mixed**: a *duty* is what a home needs once (settings, sign-in), an *offer* is
  what an app or a computer can do for others (one list, `folders/src/offers.rs`), a *job* ends.
- **A computer's owner decides, the home asks.** `allow` starts empty and masks the policy before
  anything reads it. `updates` in `config.toml` has the last word on updates.
- **The agent takes no orders from the network**, not even on loopback: its local socket knows who
  calls, and the only ports it opens carry visits to apps. No command runs whatever a caller likes.
- **Nothing is trusted on first use.** A computer without the key of its home stays unpaired.
- Never a downgrade, and never an unsigned release, for anybody who asks.
- Claude's sessions are jobs of the system, not children of the agent, so an update ends none.
- **A reader of `edge/` never links the agent or the controller** (`sh check-boundaries.sh`). It holds
  at most the one key its role needs, sends only the fixed requests of `queries/`, and answers one
  user of the system. The strongest key (Cloudflare's) sits alone, never beside code that reads
  text from the internet.
- **The key of a model service outside the home is kept by LiteLLM alone.** It passes through the
  controller once and is not stored, logged or answered.
- **A model request that was sent is never sent again.** A computer that stops half way is an error
  in words, never a whole answer.
- **No app writes in what another keeps** (`state`). Going back to a copy after an update would undo
  what the other one saved. The catalog refuses it, and the agent such an update.
- **Where an app lives is one row of `site/homes.json`**, written by `src/controller/homes.rs` alone just
  before its new computer hears of it. An app without a row lives on the first computer. The number of
  a row rises only when the app moves, or to what its computer already has when the table was lost, and
  no row is ever deleted: a lower number is an old copy. The number of an *order* is another one and
  rises with each choice.
- **No home goes back to 0.51 while a choice waits for a computer** (an older system started, an update
  taken back): 0.51 may not be able to read that choice, takes the app as being nowhere and lets it be
  turned on at the first computer too. Take the choice back first, or let its computer do it.
- iroh is async and stays inside `core/src/net/line.rs` and `core/src/net/line/`; the agent itself is threads.

## Waiting

- Try BBR3 on the line again: it keeps a small message fast beside a copy, and gets stuck on a fast path. Waits for: https://github.com/n0-computer/noq/issues/882. Since: 2026-12-28.
  On Windows also https://github.com/n0-computer/noq/issues/939. How: `.claude/skills/iroh/SKILL.md`, the traps.
- Delete what speaks to agents of before 0.52 or moves their files: every `before.rs`, `plan/src/older.rs`, `src/node/moved.rs`, `../ui/src/lib/before.ts`, their tests and the lab's `older` set. Waits for: 2027-02-01. Since: 2026-12-29.
  Only when every computer and every phone runs 0.52 or newer (Computers › Updates). What each holds and who calls it:
  `core/src/net/SPEC.md`, Agents 0.50 and 0.51. The action `roles.list` can then get its word too.
