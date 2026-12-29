# Intercept

A proxy that sees what the attached containers send out, and can answer in place of the real
server.

## Traps

- **It holds the keys to its tenants.** Whoever has the key of its CA can pretend to be any site to
  every attached container, and mitmweb shows every request in full. Only tenants trust that CA,
  never the host. The page is for admins only.
- **It fails closed.** With the proxy down, an attached container has no HTTP at all.
- **A program that ignores the proxy variables goes round it**, and nothing says so. Node needs
  `NODE_USE_ENV_PROXY=1`, which is set.
- **A program with its own list of roots, or a pinned certificate, fails its TLS.** The page lists it
  as `tls-failed`, by host.
- **To test without the proxy, unset the variables.** They are in every shell of the container.
- **Never name an addon `intercept`.** mitmweb has one, and the container exits.
- **A name without a dot is refused**, on purpose: the proxy also sits on the monitoring bridge, and a
  tenant would reach its services through it.
- `intercept_requests_total` starts each tenant at 0 so that `increase()` sees the first request. Do
  not add the per-host series to it.

## Decided

- mitmweb's own sign-in cannot be turned off, so the addon replaces it with a check of the proof that
  traefik puts on each request it let through. A container on the same bridge has no proof and is
  refused. To check it, compare hashes, never the values.
- The log has no headers and no bodies. Those are only in mitmweb's memory, and a restart empties it.
