# Immich

Photo backup, with search by content and faces.

## Traps

- **The phone app and the server must match.** When they do not, the backup in the background stops
  and says nothing.
- **Never start the server on an empty database folder.** It fills it and shows the page that makes
  the first admin.
- **vchord never goes back a version.** The data has already moved ("currently has … activated").
- **The preloaded search model must be written exactly as in Admin › Machine Learning › Smart
  Search.** Any other spelling loads a second copy that nobody uses. Change both together.
- **Its sign-in is not made from here.** The client is in the app's own settings. At the identity
  provider it needs three redirect addresses: `app.immich:///oauth-callback` for the phone, and
  `/auth/login` and `/user-settings` of its own address.
- **Its own nightly copy of the database fails on Postgres 19** with 3.4.3 ("Unsupported PostgreSQL version"), and nothing
  says so but its log. Immich 4 takes 19 (`database-backup.service.ts`).

## Decided

- Its own Postgres, outside the shared cluster: it needs the vchord extension, which only its image has.
- A new major of that Postgres is a dump and a restore into a new folder, by hand. The steps are
  above `immichPostgresImage`.
- Only the text half of the search model stays in memory, so a search never waits and the rest is free.

## Hacks

- `IMMICH_HOST` is `0.0.0.0`: on the default `::` the metrics answer every request with 400.
- Machine learning may stand on an older version than the server: one release had no `-openvino`
  image (https://github.com/immich-app/immich/issues/33470). v3.4.3 has it again. Once both are on
  one version, set `lockstep = [ "immich-machine-learning" ]` in `fleet.imageUpdates.immich`.

## Waiting

- Take `IMMICH_HOST` out and see if the metrics answer. Waits for: 2027-03-31. Since: 2026-12-28.
  The fault is in `@opentelemetry/exporter-prometheus`, which writes `http://:::8081/` as its own address.
  No issue for it was found.
