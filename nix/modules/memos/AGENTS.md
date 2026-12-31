# Memos

## Traps

- **The database's major version is part of the data.** 19 does not start on the rows of 18, and
  this image has no step that moves them. Its version stays 18 until we have one.
- `rows` and `files` belong together: a note is in one, what is attached to it in the other.

## Decided

- The database's settings are for one household on a small computer: a small cache, no helpers and
  no standby, 15 MB idle instead of 29. None of them is about what is on the disk, so rows made
  before still open (tried with 120 notes, and a kill in between). They are not for NixOS's shared
  Postgres (`modules/app-db`), which many apps use at once.
