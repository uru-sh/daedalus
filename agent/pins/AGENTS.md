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
- **The Mac takes another Linux when Daedalus starts**, not when a list comes: it stops
  the apps for a moment.

## Waiting

- Choose who signs the list, and with which key. Waits for: the operator. Since: 2026-12-28.
  By hand or by the timer of `.github/workflows/tested-list.yml`; with the release key,
  or with one of its own, which the agent must then carry before a list is signed with it.
