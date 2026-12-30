---
name: release
description: Release a new version of the agent, or go on with a release that stopped. Use when the maintainer asks for a release, and never on your own.
---

The tag is the release: once it is pushed, every installed agent is offered it, and
nobody is asked again.

1. On `main`, nothing uncommitted, on Linux with KVM and nix, `gh` signed in as
   somebody who may push.
2. Say the number and the name you will use. Without a name the last one is raised.
   Read `agent/notes/next/`: it is what every person will be told, and without a note
   there is no release (`agent/notes/README.md`).
3. `./dev release <version> [<name>]`. It raises, checks, pushes, proves, waits for
   GitHub and tags. It takes hours: run it in the background.
4. If it stops, it says why. Put that right, commit, and run the same line again: it
   goes on from there. A new commit is checked and proven again, on purpose.
5. After the tag, follow the Agent workflow to its end, and look at the release page:
   every file there, the notes readable.

Never tag by hand, never write a `proof/…` status by hand, never raise a version
without this command.
