# app-db

One Postgres, with a database and a role for each app. How to add one, connect, dump and
move to a new major is in [README.md](README.md).

## Traps

- **A restart of `podman-pg` restarts every app with a database.** One changed line in
  `app-db.nix` is enough. systemd stops them first, while Postgres still answers, and
  starts them again when it is ready: about ten seconds.
- **If Postgres dies instead**, Pocket ID cannot sign off, and its next start is refused
  for about 90 seconds (`already one instance of Pocket ID running`). It comes back by
  itself. After any restart, check instead of restarting more:
  `https://id.<baseDomain>/.well-known/openid-configuration` answers 200 within two
  minutes.
- **The base image must stay Alpine.** Its Postgres is user 70 and the data belongs to
  that number; Debian's is 105. With the wrong one `state-paths` gives the files to the
  wrong user at every start, and the database does not open.
- `claude_ro`, the read-only role, cannot connect to a database declared `private`.

## Decided

- Files do not go in the database. They go in the app's bucket (`modules/garage`).
- No pooler in front. At about 150 of the 200 connections, or at the first `connection
  refused` in an app's log, put PgBouncer there; what it breaks is in the header of
  `app-db.nix`.
- `Requires=`, not `Wants=`, from each app to Postgres. With `Wants` a rebuild could stop
  Postgres first, and Pocket ID and Healthchecks did not survive it.

## Waiting

- A weekly dump of each database, a few kept, with a ping. Waits for: the operator. Since: 2026-07-15.
  Today only disk snapshots protect it. They copy a bad migration faithfully, and the
  last good one is gone after a week.
