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
- **Whoever holds the Cloudflare account can reach everything in the home through `cloudflared`** where
  no full wall is around it. No newer setting is needed: a private route in the account does it, no flag
  of the program closes that, and its log says it at no level we read. So the system makes the wall:
  whole on a Linux (`src/os/linux/way_in.rs`), by port on a Mac (`src/os/way_in/ports.rs`).
- **What the wall holds.** On a Linux, whoever took over `cloudflared` reaches nothing in the house but the
  front's socket. They do reach many sites behind Cloudflare, at the addresses the program needs. On a Mac:
  whatever listens on port 7844, at home too, and the home's name server.
- systemd says nothing when it cannot make that wall and starts the unit without it, so the agent looks
  first (`src/os/way_in/wall.rs`). An `IPAddressAllow` opens every port of that address.
- **Never open all of Cloudflare's published ranges in it** (`CLOUDFLARE`, `src/os/linux/way_in.rs`): its VPN
  gives people's own computers addresses in them. The IPv6 ones are our own cut. If Cloudflare moves out of all
  of them the agent says `needs-update`. Compare them whenever the program's version moves.
- **Cloudflare can stop every tunnel on a Mac by a record in its DNS**, `support_tunnel_bootstrap`: then
  `cloudflared` asks `https://api.cftunnel.com` first, for ever. A Linux lets it; a Mac's wall knows ports only,
  and 443 would open the house's pages, so it reads `needs-update`. See
  `dig +short TXT cfd-features.argotunnel.com`.
- `cloudflared`'s release notes give the fingerprint of the unpacked program for a Mac. The tested list
  has the one of the `.tgz`, which is what comes down. They differ, and both are right.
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
- **On a Mac the wall around `cloudflared` is by port**, with `sandbox-exec`: port 7844, name servers and the
  front's socket. Open stays a device at home that listens on 7844, and the home's name server;
  `Report.wall` says so to the person. Its language knows no addresses, and Apple calls it deprecated: if it
  goes, nothing starts. Not taken: the packet filter "is not API" (TN3165), the App Sandbox knows no
  addresses, local network privacy lets every launchd daemon through (TN3179), and a Network Extension
  content filter needs a system extension that a person allows. A whole wall later: the small Linux of a
  Mac, with the wall it has on a Linux.
- **"Lead to this computer" is said only once an address was opened from outside** (`way_in::opened`). A line
  to Cloudflare is "connected": it stands with other rules, a silent front or a deleted name too.
- **For who wires the way in** (`src/node/way_in/`): "no address leads here" is a word of its own in the
  home's message, because a field that is missing reads as `None` too, and `agree(None)` deletes a key that
  only a new sign-in at Cloudflare brings back. The home writes its row before it sends the key. `gone` and
  `agree` wait for the program to end, minutes at worst: never on the thread that reads the home's line.
  After each new line to Cloudflare an address is opened from outside again, or "lead to this computer" is
  never said.
- iroh is async and stays inside `core/src/net/line.rs` and `core/src/net/line/`; the agent itself is threads.

## Waiting

- Let people depend on the way in from the internet, with the signed list published (`LIST_PUBLIC_KEYS`, `src/node/tested.rs`). Waits for: the operator. Since: 2026-12-30.
  Until then **nobody may depend on it**: the list has no key, so a mended `cloudflared` reaches a computer only with a new release of the agent.
- Let an app on a Mac have an address: `TRIED` in `src/os/macos/way_in.rs` becomes true, and until then `keep` refuses. Waits for: the operator. Since: 2026-12-30.
  The port wall has to be seen to hold on a real Mac first (`way-in start ID --untried`).
- Try BBR3 on the line again: it keeps a small message fast beside a copy, and gets stuck on a fast path. Waits for: https://github.com/n0-computer/noq/issues/882. Since: 2026-12-28.
  On Windows also https://github.com/n0-computer/noq/issues/939. How: `.claude/skills/iroh/SKILL.md`, the traps.
- Delete what speaks to agents of before 0.52 or moves their files: every `before.rs`, `src/node/moved.rs`, `../ui/src/lib/before.ts`, their tests and the lab's `older` set. Waits for: 2027-02-01. Since: 2026-12-29.
  Only when every computer and every phone runs 0.52 or newer (Computers › Updates). What each holds and who calls it:
  `core/src/net/SPEC.md`, Agents 0.50 and 0.51. The action `roles.list` can then get its word too.
