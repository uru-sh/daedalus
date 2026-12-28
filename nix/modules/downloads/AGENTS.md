# Downloads: the VPN way out

gluetun holds a WireGuard tunnel and the network namespace that other containers join.
FlareSolverr lives in it for whoever needs it. The apps are declared elsewhere.

## Traps

- **A new gluetun container restarts everything in its network.** `fleet.networkGroups`
  is the list. Say so before you change its command, its image or its listeners.
- **A stuck tunnel looks healthy.** `podman ps` says `Up 4 days` with its ports while it
  restarts in a loop inside, and everything in it answers 502. Read gluetun's log, not
  the app's: `restarting VPN because it failed to pass the healthcheck`. Restart its
  unit; everything in it restarts too.
- **From inside, the host is `host.containers.internal`.** The server's address on the
  network means the container itself.
- **Nothing in the tunnel publishes a port on the host.** Only the owner could. Declare
  the listener and its readers once in `fleet.services.exitListeners`; each reader gets a
  link and an address of its own in `site/network.json`. A tunnel never joins
  `traefik-net`.
- **One key, one live tunnel.** Two tunnels with the same key fight. A second way out is
  a second key.
- The provider shows the private key once, at export. The encrypted copy in the home's
  vault is the only one; lost means a new export.
- Prometheus keeps the old instance name on purpose, so the graphs do not break.

## Decided

- Owners and clients are both made by `providers/vpn`: `exit <name> { network = …; profile = …; }`
  for an owner (`namespaceKind = "vpn"`), `tenant <id> { … }` for a client, which sets `join` and so
  gets the network flag and the dependency. The library under it, `platform/lib/gluetun-lib.nix`,
  is imported by path: as a module argument it would recurse.
- gluetun's list of bad names is off (`BLOCK_MALICIOUS`). It refuses the book sites, which
  change address too often for a list of exceptions. Here the tunnel is the protection.
- The pin is `:latest` by digest: its master branch. The `v3.41` line lacks fixes that
  master has, a leak of a WireGuard routing rule among them. One pin moves every tunnel.
- The tunnel's files stay in `<stateRoot>/tv/gluetun`, where they were before the module
  moved. Moving a live tunnel's files gains nothing.

## Waiting

- Move gluetun from master to the stable line. Waits for: https://github.com/qdm12/gluetun/releases from v3.42.0. Since: 2026-12-19.
- Take the fix for FlareSolverr's open advisory; until then it is only reachable inside the tunnel. Waits for: https://github.com/FlareSolverr/FlareSolverr/releases from v3.5.3. Since: 2026-10-26.
