# The pins

The one format for "this version of this thing, by its fingerprints", and what may
follow what. [README.md](README.md) is the format; the tests read its examples. The
list of tested versions, a home's tools and the Mac's Linux are written in it.

## Traps

- **A fingerprint is of one processor's build.** A registry's tag, and a server's
  `site/images.lock.json`, name all the builds together with another one. The same
  version by another fingerprint is not newer: `compare` decides, not the digest.
- **Reading must stay lenient.** A field nobody knows is passed over, or every
  computer in the world would refuse the first list that has a new one. What must not
  be passed over is a word in `needs`.

## Decided

- **A tag that came from the internet is never pulled**, only a fingerprint
  (2026-12-28).
- **Of two lists the later `made` counts.** An old list never comes back, whoever
  signed it. `until` stops nothing: an app that runs goes on, and the screen says there
  is no news.
- **The signature is over the bytes as they are**, with words of its own before them,
  so one made for a release of the agent is not one for a list.
- **The list has a key of its own and is signed by hand** (2026-12-28): never a
  release's key, and no timer and no secret on GitHub. A leaked one cannot replace the
  program, and nobody who can write to `main` can sign.
- **The Mac takes another Linux when Daedalus starts**, not when a list comes: it stops
  the apps for a moment. Nobody presses for it, so it never goes to an older one, nor
  to one that shuts the way back (`by_itself`).
- **An update of an app is of the same repository**, so a list offers no other maker's
  image in its place.

## Waiting

- Make the key of the list (README.md, "The key of the list"). Waits for: the operator. Since: 2026-12-28.
  Its public half goes in `agent/src/node/tested.rs`. Until then no list is asked for, and each Daedalus uses the one it was built with.
