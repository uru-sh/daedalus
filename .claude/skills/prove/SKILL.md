---
name: prove
description: Run the tests that need whole virtual computers or a real Mac, PC or iPhone, and write the result on the commit. Use for a change to installing, joining, apps, updates, networks or removal, before a release, and to add such a test.
---

`nix/tests/proofs.json` is the list; `nix/tests/README.md` shows it as a table.

1. `./dev prove` says when each last worked and which are due.
2. Commit first: a proof tests a commit, never the files beside it.
3. `./dev prove <name>` on Linux with KVM and nix. `--here` while the commit is not on
   GitHub; without it the result is written on the commit as `proof/<name>`.
4. One at a time: each takes gigabytes of memory, and from half a minute to an hour.
   Run it in the background and read the log it names.
5. `./dev prove --by-hand <name>` is for a person in front of the real thing. Never
   answer it for them.

A proof that fails is a finding. Do not run it again until it passes: read which step
was the last that worked, and find out why.

**To add one**: a package `vmtest-<name>` in `flake.nix` and a row `<name>` in
`proofs.json` (`days`: how old a result may get; `release`: whether a release waits for
it). A script: a row with `run`. For a person: a row with `byHand`, its steps. Then
`./dev fix proofs-table`.
