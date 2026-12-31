# Cloudflare tunnel

The way in from outside for web pages: the tunnel, and `cloudflared-route-sync`, which keeps the
public names in Cloudflare the same as the published apps.

## Traps

- **Any name that points at the tunnel and is not declared is deleted**, whoever made it.
- **A declared name that already points elsewhere is left alone, and the unit fails.** Delete the
  record in Cloudflare or give the app another name. Trying again does not help.
- Cloudflare shows the tunnel's secret once, when the tunnel is made. The encrypted copy in the
  vault is the only one.
- **Do not give the container an address for `traefik`** (`--add-host`). It wins over the bridge's
  names and sends the whole tunnel through the host's port.
- The tunnel uses QUIC only. A network that blocks UDP 7844 has no tunnel.
- If it cannot register because of names, the home's DNS is down and took it along. Adding
  `--dns=1.1.1.1` to its options gets it back.
- A body over 100 MB is refused by Cloudflare. An app that takes larger files gets them in pieces.
- The agent's own code for Cloudflare (`agent/src/controller/cloudflare.rs`) deletes only what carries
  its mark. What this script made carries another, so it would leave it standing for good.
  `daedalus-agent cloudflare look` says, reading only, what that code would change here.

## Decided

- The tunnel speaks plain HTTP to Traefik's `cfweb` door. Cloudflare already ended the TLS.
- `proxyIngress` sends everything to Traefik, which then chooses. A new app does not restart the tunnel.
