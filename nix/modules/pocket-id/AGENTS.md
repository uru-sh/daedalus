# Pocket ID

The identity provider: every sign-in in the home goes through it, by passkey. `clients.nix`
declares the apps that use it (`fleet.ssoClients`) and keeps them the same in Pocket ID.

## Traps

- **It cannot go back.** A new version changes the database at its first start, and the old
  one then refuses it. Update it alone, never in a batch: a batch that is undone takes every
  sign-in with it.
- **Every declared client is confidential.** An app that does not send its secret gets
  `invalid_client` after a redirect that looked fine. A client made by hand as public is
  overwritten at the next run, and nobody notices until somebody signs in.
- **The sync adds and corrects, it never deletes.** The client of a removed app stays until a
  person deletes it.
- **A group name it does not know stops the whole sync**, and the clients after that one are not
  corrected. Look at its log when a new app cannot sign in.
- `ENCRYPTION_KEY` locks the signing keys in `/app/data`. Do not change it: the stored keys
  would have to be encrypted again. A restore needs the database and that folder.
- **To change a client's secret**: delete its line in
  `<stateRoot>/pocket-id/secrets/client-secrets.env`, rebuild, and restart `podman-traefik`
  by hand if the client is one of its gates. Traefik keeps the old value in memory.
- To test a secret without a passkey, send a false code to the token endpoint:
  `invalid_grant` means the secret is right, `invalid_client` that it is wrong.
- An app that reads the discovery page while it starts (gatus, zot) dies or starts broken if
  Pocket ID is not up yet. Add it to `fleet.sso.discoveryConsumers`; write no wait of your own.
- The image brings no shell tools to count on. The sync copies in its own `curl`.

## Decided

- Passkeys only: sign-in by e-mail code stays off. If every passkey is lost, `pocket-id
  one-time-access-token <user>` inside the container makes a link.
- Secrets of clients are made on the server, not kept in the vault. A secret somebody has to
  type is a second step to forget, and one render serves every client: one forgotten step
  would break every sign-in.
- Traefik does not wait for the client sync. A sick Pocket ID must not close the way in.
- Through the tunnel the admin API (`/api/admin/`) is refused. At home it stays open for the
  admin pages.
- Settings made in the admin pages (session length, mail, enabled features) live in the
  database. Each has a variable that wins over the page and locks that field. They get declared
  the next time one has to change, or after a restore that lost them.
- Not used, though this version offers it: `PATCH` instead of `PUT` in the sync, a scoped key for
  the control plane, metrics (`OTEL_METRICS_EXPORTER=prometheus`, port 9464), sign-out sent to
  the apps, the audit log sent to Loki. Take them with the next change to the part they touch.

## Hacks

- `pocket-id-cleanup-marker-repair` rewrites one value in the database before each start. A past
  version changed how it writes a date and did not convert the old one, so the cleaning of
  expired data stopped. It does nothing to a healthy database. It can go when no database from
  before that change will be restored.
