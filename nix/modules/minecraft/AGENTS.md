# Minecraft

A Paper server that people play on, from the internet.

## Traps

- **What keeps strangers out is the account check and the list, both at login.** Never the port:
  crawlers find it. `ONLINE_MODE` off lets anyone take any name.
- **`/whitelist add` in the game lasts until the next sync.** The list of the control plane wins. An
  empty list refuses everybody, and that is a good state.
- **`--cap-drop=ALL` alone stops the container in a second.** The entrypoint starts as root and
  needs SETUID and SETGID to become the server's user.
- **The backup must run as root.** `level.dat` is readable only by the server's user, and a copy
  without it looks complete and restores nothing.
- **`save-on` must run whatever happens to the backup.** Without it the server writes nothing more to
  disk.
- **A new version changes the world for good.** The updater takes a snapshot first.
- **Set `--memory` and `--memory-swap` both.** Podman's default for the second is twice the first.

## Decided

- The router forwards the port. Traefik chooses by the TLS name, and this protocol has no TLS. The
  Cloudflare tunnel carries plain TCP only to a machine that runs `cloudflared`, and Spectrum cannot
  use the tunnel for TCP.
- A network of its own (pasta), not the shared bridge: the bridge would hide each player's address,
  and a ban needs it. If pasta fails, a private bridge is the way back.
- The list is given to the running server, never through the environment: that would restart it and
  throw everybody out.
- Metrics come from the status ping, not from a plugin: plugins lag behind each version. It has no
  tick rate; for that, ask `spark`.
- The backup is a job of the host, not a container beside the server, so a failure mails.
