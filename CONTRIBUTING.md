# Contributing

Daedalus runs on the computers it looks after: a Rust program (`agent/`), NixOS
modules (`nix/`) and pages in the browser (`ui/`). No Node process runs anywhere; Node
only builds the pages.

## From a clone to a checked change

You need git, [nix](https://nixos.org/download/), and podman or docker, on Linux.
Nothing else: Rust and Node come in containers. (On a Mac the same commands work
with rustup, Node and nix installed.)

```
git clone https://github.com/uru-sh/daedalus
cd daedalus
./dev check pages-install pages-types pages-lint
```

The first run makes the Node container and downloads the packages: a few minutes, once.
Now change something, a text in `ui/src/` for example, and look again:

```
./dev check pages-types pages-lint pages-test
git commit -am "What it does now, in one line"
```

The last lines say what failed. `./dev fix pages-lint` lets a
step repair what it can; formatting is never yours to do by hand.

## The checks

`./dev` alone lists its words. The two you need:

- `./dev check`: the quick steps of everything, for while you work.
- `./dev check all`: every step this computer can run, before you open a pull request.
  The first time takes an hour or so and 20 GB, since all of the Rust is compiled for
  each system; later runs take minutes.

Or a part: `agent`, `phone`, `session-host`, `pages`, `website`, `nix`, `scripts`. The list
is [`dev.d/steps.json`](dev.d/steps.json), and GitHub runs the same one, so green here is
green there, but for what only a Mac or Windows can run.

`./dev prove` runs whole virtual computers: installing on a clean Ubuntu, two computers
that join, an app put on another one. You need it when you change those;
[`nix/tests/README.md`](nix/tests/README.md) has the table.

Build output is in `~/.cache/daedalus-dev`. Delete it whenever you like. `DEV_CACHE`
puts it elsewhere, `DEV_JOBS` says how much runs side by side (2), and `DEV_MEMORY` limits
each container (`10g`).

## What a change also needs

- **An operation of the pages** (`agent/controller-core/src/operations/`) or a type that
  crosses the wire: `./dev fix agent-generated` writes the TypeScript.
- **`ui/package.json`**: every package is a `devDependency`, and none younger than seven
  days is taken. A changed lock file changes the `pnpmDeps` hash in
  `nix/pkgs/controller-assets.nix`; `./dev check nix-fingerprints` says the new one.
- **`Cargo.toml`**: `./dev fix locks`.
- **An app that is a folder** (`nix/modules/<id>/app.json`): nothing outside names it.
  `./dev check without guards` says in seconds what does or what needs it, and
  `./dev prove without-agent without-pages without-hosts` builds everything with every such folder gone.
- **A new `.nix` file** in `nix/platform/`, `nix/stacks/daedalus/` or `nix/modules/<id>/` is
  read by itself once git knows it: `git add` it, or nix does not see it.

The controller's tests answer every operation of the pages from recorded examples, so
most changes need no server. What a checkout cannot do is change a real one: deploy,
build an app, update an image. Such a change is reviewed as code with a test.

## Where to read on

[ARCHITECTURE.md](ARCHITECTURE.md) is the whole, `agent/README.md` and `nix/README.md`
the two halves. `.claude/rules/` holds the rules for each part, and `.claude/skills/` how to
check, prove, release and share work: written for agents, and as good for people.
