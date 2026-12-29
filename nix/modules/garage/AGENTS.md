# Garage

The home's S3 store: every app's files, one bucket and one key each. What an app may expect of it,
the restore and the commands to look inside are in [README.md](README.md).

## Traps

- **It cannot go back.** Once a newer Garage has opened the store, an older one refuses it. Read
  the release notes first.
- **An app's key lives in its env file, not in Garage** (`<machineState>/garage/<name>/env`; the
  README says how to change it). Garage never takes a deleted key's id again: if somebody deletes
  the key in the console, the app's bootstrap fails until that file is deleted too.
- **Whoever opens the console can read every key's secret.** It borrows an app's key to show a
  bucket's files. Admins only.
- Restore the metadata and the blocks from the same snapshot, never one without the other.
- `client/object-store.ts` is copied as it is into every app. Change it here, then copy it out.
  Its `objectResponse` sends an `ETag` but does not answer `If-None-Match`; a route that wants to
  answer 304 does it itself.
- The commands need the RPC port, which is open only inside the container: use `podman exec garage
  /garage …`.

## Decided

- No master admin token. The bootstraps go through the RPC port, so there is no token to lose.
- An app's key reads and writes files and owns nothing. The bucket's settings are the platform's.
- SQLite, not LMDB, for the metadata: LMDB can break after a power cut and limits the length of names.
- No compression and no scrub by Garage. The disk does both, and with one copy Garage could find
  damage but not repair it.
- The console is garage-ui. Garage had none of its own when it was chosen. It has one since 2.6;
  nobody has compared them yet.

## Waiting

- Look at Garage 3: it renames most metrics (check what the pages read) and gives the image an entrypoint. Waits for: 2027-03-01. Since: 2026-12-28.
  https://git.deuxfleurs.fr/Deuxfleurs/garage/releases (a beta today)
