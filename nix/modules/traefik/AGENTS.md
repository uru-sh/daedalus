# Traefik

The reverse proxy. It turns `fleet.webApps` and `fleet.traefikRoutes` into rules, serves the
home on 443 and gives the tunnel a door of its own, `cfweb`.

## Traps

- **One router on both `websecure` and `cfweb` answers 404.** Traefik turns TLS on for the whole
  router, and the tunnel speaks plain HTTP. `exposeRemotely` makes two routers; do not write one
  by hand. A gate goes on both.
- **Do not replace the published ports with systemd sockets.** Publishing 80 and 443 also makes
  the rule that lets a container reach Traefik through the host. Gatus and Traefik's own sign-in
  need it. It was tried and undone.
- **In the access log everyone at home has a bridge's address.** Rootless port publishing
  rewrites it. Only requests from the tunnel carry the real one.
- **A gated app has no icon on a phone.** iOS asks for the icon without a session and gets the
  sign-in page. Put the icon and manifest paths in `authBypassRule`. iOS remembers: remove the
  shortcut and add it again.
- **A path that skips the gate has no identity headers.** The app must check that caller itself.
- `acme.json` holds the private keys: never open or edit it. Copy it before work on the disks,
  because Let's Encrypt limits how often it gives the same certificate again.
- **A name added later to the wildcard certificate may never be requested.** Traefik renewed what
  it had and did not ask for the new one. Seen in version 3, not tried again since.
- Traefik is on the network of every app, so their container names must differ: no `web`, `app` or
  `api`. It joins them while it runs ([own-networks](../../platform/own-networks/AGENTS.md)).
- `/metrics` has a rule of ours where apps have their own networks: `own-networks-rules.nix`.
- What a middleware holds, the API on 8080 prints. That is why only `apiReaders` can read it.

## Decided

- An app gives its upstream in words, one of three: a container on the bridge (`serviceName`), an
  address (`serviceUrl`), or `isolated`, a bridge shared with Traefik alone, for an app that
  believes a header.
- The sign-in plugin is part of the build and not downloaded at start, so a start needs no
  network. Its version moves by hand.
- One wildcard certificate, so every published name is one label under the domain.
- Session cookies belong to one host. A cookie for the whole domain could be replayed by any app.
