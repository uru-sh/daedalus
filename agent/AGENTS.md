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
  `src/node/containers/state.rs`), unless an older one must not start anything meanwhile. A new word
  inside a plan stays out of every file that holds one: `plan/src/kept.rs` says it beside the plan, where
  that agent reads past it, and it is gone once that agent acts.
- **An app that says it needs no internet does not start where `ip` (iproute2) is missing**, and says so.
  The Mac's small Linux has it from the image after `mac-linux-v3` on.
- **A container gets the agent's own score for a full memory** unless it is given one. The agent's says
  "never", so every container has to say its own (`src/node/containers/render.rs`).
- **Podman's `OOMKilled` is not asked.** It stays true until the container is made again, also after a
  process of the app was killed and the app went on, and Ubuntu 24.04 (podman 4.9.3, conmon 2.1.10)
  never sets it. The newest `died` event has to have exit code 137, and the kernel's log to name the
  container just before (`oom-kill:… task_memcg=…libpod-<id>`). Its time is the journal's: the
  kernel's own clock drifts, and stands still while a laptop sleeps.
- **`uru-apps` cannot read the journal**, where podman writes events by default: every call says
  `--events-backend=file`.
- Model servers have a page of their own: [the Lemonade folder](../nix/providers/lemonade/AGENTS.md).
- The way in from the internet has one too, with what its wall holds: [the cloudflared folder](../nix/modules/cloudflared/AGENTS.md).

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
  user of the system. The strongest key (the one to Cloudflare that a home keeps) sits alone, never
  beside code that reads text from the internet. A person's own sign-in there is not kept: the
  controller holds it in memory for one change and ends it at Cloudflare (`src/controller/cloudflare.rs`).
- **The key of a model service outside the home is kept by LiteLLM alone.** It passes through the
  controller once and is not stored, logged or answered.
- **A model request that was sent is never sent again.** A computer that stops half way is an error
  in words, never a whole answer.
- **No app writes in what another keeps** (`state`). Going back to a copy after an update would undo
  what the other one saved. The catalog refuses it, and the agent such an update.
- **Where an app lives is one row of `site/homes.json`**, written by `src/controller/homes.rs` alone just
  before its new computer hears of it. An app without a row lives on the first computer. The number of
  a row rises only when the app moves, or to what its computer already has when the table was lost, and
  no row is ever deleted: a lower number is an old copy. The number of a computer's *list* is another one
  and rises with each change.
- **What the home wants on a computer is one list, and its own computer is no exception** (`src/list.rs`).
  A second way to start an app is a second way to start it twice. A server that NixOS makes is the one
  other: there an app is a unit, and Apply starts it.
- **Keep a home on NixOS off 0.51** once it ran 0.52: 0.51 cannot read its `placed.json`. It then puts and
  takes off nothing. The released 0.51.0 also lets an app of another computer be turned on at the first
  one; the engine after it (8752adbd4) turns on none. What runs goes on, and 0.52 finds all of it again.
- **An address on the internet** (`src/controller/address.rs`, `src/node/way_in/`): the home writes its row before a
  computer or Cloudflare hears of it. Its look at each computer closes what has no row, and opens nothing: so
  `way-in start` by hand, in a home, is undone within minutes. "No address leads here" is a word of its own in the
  message, because a missing field reads as `None` too, and `agree(None)` deletes a key that only a new sign-in
  brings back. `gone` and `agree` can wait minutes for the program to end: never on the thread that reads the line.
- iroh is async and stays inside `core/src/net/line.rs` and `core/src/net/line/`; the agent itself is threads.

## Waiting

- Give the sign-in with Cloudflare its client (`[controller.cloudflare]`, `client` and `rights`), and make it the default. Without it no page offers an address. Waits for: the operator. Since: 2026-12-30.
  What only a try at the real Cloudflare can tell is in the header of that file.
- Let people depend on the way in from the internet, with the signed list published (`LIST_PUBLIC_KEYS`, `src/node/tested.rs`). Waits for: the operator. Since: 2026-12-30.
  Until then **nobody may depend on it**: the list has no key, so a mended `cloudflared` reaches a computer only with a new release of the agent.
- Let an app on a Mac have an address: `TRIED` in `src/os/macos/way_in.rs` becomes true, and until then `keep` refuses. Waits for: the operator. Since: 2026-12-30.
  The port wall has to be seen to hold on a real Mac first (`way-in start ID --untried`).
- Try BBR3 on the line again: it keeps a small message fast beside a copy, and gets stuck on a fast path. Waits for: https://github.com/n0-computer/noq/issues/882. Since: 2026-12-28.
  On Windows also https://github.com/n0-computer/noq/issues/939. How: `.claude/skills/iroh/SKILL.md`, the traps.
- Delete what speaks to agents of before 0.52 or moves their files: every `before.rs`, `plan/src/older.rs`, `src/node/moved.rs`, `../ui/src/lib/before.ts`, their tests and the lab's `older` set. Waits for: 2027-02-01. Since: 2026-12-29.
  Only when every computer and every phone runs 0.52 or newer (Computers › Updates). What each holds and who calls it:
  `core/src/net/SPEC.md`, Agents 0.50 and 0.51. The action `roles.list` can then get its word too.
