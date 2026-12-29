# Nextcloud

Files, calendar and contacts. The steps of an upgrade are in the header of `nextcloud.nix`.

## Traps

- **The database's address and password are in `config.php`.** Once installed, the image never reads
  `POSTGRES_*`. After the password is made again, write the new one there too.
- **A rollback of the folder does not bring the database back.** It is on the shared cluster: take a
  dump of its own before an upgrade.
- **One major at a time.** It refuses to skip one.
- **Never mount one file, or a folder, over `/var/www/html/config`.** The entrypoint copies its own
  files there. Give a setting as `NC_<key>` in the environment.
- **Its sign-in is not made from here.** The client is in the app's own database (`user_oidc`), so a
  change at the identity provider must be made there by hand. The client there needs both redirect
  addresses, `/apps/user_oidc/code` and `/index.php/apps/user_oidc/code`.
- `occ db:schema:check` ends with 1 on a healthy server.

## Decided

- Only the folders it serves are mounted, never the whole pool: it is on the internet, and a break-in
  must not reach the rest.
- `cron.php` runs from a timer of the host. The image has no cron.
- Redis stays on the image's own setting (`REDIS_HOST`, phpredis). Nextcloud also has a newer
  `KeyValueCache`. What would change this: the `redis` key is announced for removal. Then drop
  `REDIS_HOST`, render a config file, move the shared cache first and the locks after.
