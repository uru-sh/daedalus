# daedalus — the engine repo

Notes for a Claude Code session working here. Read this, then let the
path-scoped rules load as you touch files.

## What this repo is

- **The control plane** (`agent/`, Rust: the controller serves the pages and
  answers every operation), its browser UI (`ui/`, React 19 + TanStack
  Router + Tailwind v4 + shadcn, built to static files by `controller-web/`)
  and its public website (`website/`, a
  standalone pnpm project deployed to GitHub Pages by
  `.github/workflows/website.yml`; its docs page inventories the
  operator's external setup — keep it honest about what this repo
  contains). Public: `uru-sh/daedalus`.
  The front page is a build of its own (`website/landing/`,
  `vite.landing.ts`): plain HTML and one script. It shows the apps that have
  a picture in dots in their folder. What everything looks like is in
  [look/](look/AGENTS.md).
  `/integrations` reads
  `website/src/data/services.ts`. An entry means the engine or the reference
  box really runs or reaches that service; add or remove one by editing the
  file, and nothing on the page prints a count. Each entry names its vendored
  official mark (`website/src/assets/icons/<id>.*`) and where it came from
  (the credits table); a service with no official mark is left out, never
  given a monogram. The
  site build fails if a `nix/modules/<id>` has no entry (give a module with no
  mark of its own `hidden: true`) or an entry has no icon file.
- **The app builder.** The box's GitHub App takes the push webhook; the
  queue, the scheduler and the reporting are `agent/deploy/`. App repos carry no
  workflow files — [BUILDS.md](BUILDS.md).
- **The NixOS side** (`nix/`): `platform/`, `stacks/daedalus/` (the control
  plane, the builder, the controller and root helper, the root verbs'
  `host/*.sh`) and the catalog `modules/<id>/`, exported by the root
  `flake.nix` as one module, `nixosModules.default`. `init` (`agent/init`)
  writes a new machine's configuration; `example-host/` is its output with
  more switched on, and evaluates as a whole host in `nix flake check`. What is
  missing here is in `nix/README.md`, "What is NOT done yet".
- **The agent** (`agent/`) and **the session host** (`session-host/`), each
  with its README.

This repo has exactly ONE branch, `main`, always. Never create another.

## The dev loop

The operator's box builds the controller and the UI's files from the engine
rev its configuration locks. No Node process runs and there is no image.
Nothing in this checkout is live: `ui/` and `nix/` alike reach the box
only through a commit.

1. Edit, run the checks below, commit on `main` (as `santiago`; stage by
   path), `git push origin main` — pushing is the normal step, because a
   host's lock must only ever name a rev a fresh clone contains.
2. In the configuration (`/etc/nixos`): `nix flake update daedalus`, then
   its rebuild loop. A failed build refuses the switch. System › Updates
   › Engine is step 2 as one button, reverting if the control plane does
   not come back.

What a change also needs:

- `ui/package.json` → every package is a `devDependency`; a lockfile change
  also moves the `pnpmDeps` hash (`./dev check nix-fingerprints` names the new one) in `nix/pkgs/controller-assets.nix`.
- an action (a page's, the phone's, an AI's) → its one entry in
  `agent/controller-core/src/operations/`, then `./dev fix agent-generated`, which
  writes `ui/src/server/` and the phone's names.
- what a person can notice → its note, one small file in `agent/notes/next/`
  (`agent/notes/README.md`): the release page and every update screen say it from there.
- routes added/renamed → `tsr generate` (the typecheck gate runs it).
  `ui/src/routeTree.gen.ts` is generated and gitignored.
- `nix/` → `nix fmt` + `nix flake check`; `.claude/rules/nix-engine.md` loads on `nix/**`.

## Verify before calling it done

The skills say how: `check`, `prove`, `release`, `delegate` (`.claude/skills/`).

`./dev check` runs the quick steps and `./dev check all` every one that runs on
this computer: the list GitHub runs too (`dev.d/steps.json`). `./dev check agent`,
`./dev check pages-test`: one set, or one step. Rust and Node come in containers,
so the host needs only nix and podman or docker. What failed is named in the last
lines, with its log. `./dev` alone lists the rest.

Pages under the SSO gate: `shot daedalus`, which drives the shotter image
against the controller's web socket with the reader token (a GET carrying it
reads with no identity). Reads only: a driver that presses a button is refused.

```
shot daedalus quick /<page> [label]
shot daedalus run <driver>.mjs [label]
```

Read `events.json` in the run dir before trusting the PNGs; the baseline
is zero page errors.

## Where knowledge is

Each folder says what must be known about it in its own `AGENTS.md`: traps, decisions,
hacks, what we wait for. It loads when you Read a file there, not when you `cat` one, and
it is gone after a compaction: Read it again. When you learn, decide or work around
something, write it there in the same commit; `.claude/rules/knowledge.md` says where
each kind of fact goes and what is never written. This repository is public: a fact of
one home goes to that home's configuration.

## The rules are the guides

- `.claude/rules/daedalus-app.md` (loads on `ui/**`): the architecture
  map, the data-flow rules, the style rule.
- `.claude/rules/daedalus-ui.md` (loads on components, routes, module
  views and the stylesheets): how to write a component.
- `.claude/rules/nix-engine.md` (loads on `nix/**`, `flake.nix`,
  `example-host/**`): no box identity, the engine declares and the host
  defines, no container pins.
- `ARCHITECTURE.md` and `BUILDS.md` are the design for a reader outside
  the code (the MCP server serves both to agents).

When they disagree with code you find, the rule wins and the code is the
bug.

## Commits

Commit often. This clone is one of the box's project workspaces: a timer
fast-forwards it every 30 minutes, but leaves a dirty or diverged tree
alone, so local work is never overwritten.
