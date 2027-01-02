---
name: check
description: Find out whether a change to this repository is right. Use after an edit, before a commit or a push, when a GitHub check is red, and to add a check.
---

1. While you work: `./dev check`, the quick steps, or only what you touched:
   `./dev check agent`, `./dev check pages`, `./dev check nix`. One step by its
   name: `./dev check pages-test`.
2. Before a push: commit, then `./dev check all`. It says which steps this computer
   cannot run (a Mac's, Windows'); GitHub runs those.
3. Red: the last lines name each step that failed and its log. Read the log. If the
   step can repair itself, the next line says so: `./dev fix <name>`.
4. The exit code is the answer. Do not search the output for a word, and do not
   call something checked that was not run.

A red step you did not cause: check the commit before yours the same way, and say so.
Never skip a test to get past it.

**To add a check**, add one row to `dev.d/steps.json`: `name`, `set`, `when` (`fast`:
seconds; `all`; `asked`: only by name), `needs` (`rust`, `node`: their container;
`nix`, `podman`, `jq`…), `on` for other systems than Linux, `after` if it uses what a
step of a set above makes, `alone` if it builds with nix, `run`, and `fix` if it can repair itself. GitHub runs it as
well, with no workflow to edit; a new `set` has to be named in one, and
`./dev check steps` says so until it is.
