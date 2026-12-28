# Daedalus: what is still missing

This file only looks forward: what landed is in git history, how
things work is in [ARCHITECTURE.md](ARCHITECTURE.md), [BUILDS.md](BUILDS.md)
and each folder's `AGENTS.md`. A row goes when its work lands.

## Held features

Wanted, not being built. The numbers are stable, because code cites them; a
missing number is a feature that landed or was dropped.

| # | Feature |
|---|---|
| 1 | A preview for every branch of an app: its own address and its own copy of the database. Before any is on by default: a list of the variables a preview may have, and a person's yes for a branch from a fork |
| 2 | A check after every app's deploy: a browser that signs in and does what the app is for. Most apps have only the deploy's HTTP check |
| 3 | End-to-end suites that need a filled database. Comes after 1 or 11 |
| 4 | A Git server of the home, mirroring each repository to and from GitHub, so pushes, review and checks go on when GitHub is down |
| 6 | Machines as providers, what remains: counters for each model, a switch for a fixed address, telemetry on a Mac without starting tools |
| 8 | Feature flags from a service of the home, wired for each app |
| 9 | An app's secrets: turn a variable into a secret, rotate the ones the server makes, one for the build only or for previews only |
| 10 | What every app must do, as small packages on the home's own mirror |
| 11 | GitHub runners on the server and on Windows, an account of their own on a Mac, metrics and mail |
| 12 | Before a module is switched off, what depends on it |
| 13 | The server's own System page drawn from the same reports as any machine's |
| 14 | Lemonade managed by the agent, what is unproven: on Windows a restart in the middle of an install, a failed check that goes back, and Start, Stop and always-on pressed from the page; on a Mac and Linux, install and power |

## Parked

Not planned. Each has a place it would go, so nothing built now shuts it out.

| What | Where it would go |
|---|---|
| A NixOS image of our own | Its content is `init` |
| An SDK and a marketplace | Modules from outside the engine, with permissions they ask for |
| Tailscale beside WireGuard | A second provider of remote access |
| Model servers other than Lemonade | A second provider for models |
| T3 Code on the other computers | A thing each computer can have |
| A tunnel for the whole phone, not only for Daedalus | The phone app |

## Small work

- CodeQL reads the TypeScript and the workflows, not the Rust.
- No test proves that a secret never reaches a status file, a build log or the
  output of a verb. `lib/redact.test.ts` covers error text alone.
- `mkRootlessContainer` does not pass `--init`, so a process that never reaps
  its children fills a container with dead ones. Making it the default is one
  line that restarts every container.
- A build repository is followed by its name, not its id, so a rename loses it.
- The root helper's verbs have no reference for their payloads but the scripts.

## Not in 1.0

Several domains, or certificates that are not wildcards; a second provider for
the proxy, sign-in or DNS; modules from other authors; an installer image;
Cloudflare Access; creating a Cloudflare account (no public API); made secrets
kept as sops; configurations that are not flakes; Mermaid drawn on the website;
a certificate to sign the Windows agent. And by decision: no second container
engine, no control plane whose wishes live outside git, no database container
for each app.
