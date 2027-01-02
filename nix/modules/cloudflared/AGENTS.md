# Cloudflare tunnel

The way in from outside for web pages: the tunnel, and `cloudflared-route-sync`, which keeps the
public names in Cloudflare the same as the published apps.
On a computer without NixOS the agent runs `cloudflared` itself (`agent/src/node/way_in/`).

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

The agent's own `cloudflared`:

- **Whoever holds the Cloudflare account can reach everything in the home through `cloudflared`** where
  no full wall is around it. No newer setting is needed: a private route in the account does it, no flag
  of the program closes that, and its log says it at no level we read. So the system makes the wall:
  whole on a Linux (`agent/src/os/linux/way_in.rs`), by port on a Mac (`agent/src/os/way_in/ports.rs`).
- **What the wall holds.** On a Linux, whoever took over `cloudflared` reaches nothing in the house but the
  front's socket. They do reach many sites behind Cloudflare, at the addresses the program needs. On a Mac:
  whatever listens on port 7844, at home too, and the home's name server.
- systemd says nothing when it cannot make that wall and starts the unit without it, so the agent looks
  first (`agent/src/os/way_in/wall.rs`). An `IPAddressAllow` opens every port of that address.
- **Never open all of Cloudflare's published ranges in it** (`CLOUDFLARE`, `agent/src/os/linux/way_in.rs`): its VPN
  gives people's own computers addresses in them. The IPv6 ones are our own cut. If Cloudflare moves out of all
  of them the agent says `needs-update`. Compare them whenever the program's version moves.
- **Cloudflare can stop every tunnel on a Mac by a record in its DNS**, `support_tunnel_bootstrap`: then
  `cloudflared` asks `https://api.cftunnel.com` first, for ever. A Linux lets it; a Mac's wall knows ports only,
  and 443 would open the house's pages, so it reads `needs-update`. See
  `dig +short TXT cfd-features.argotunnel.com`.
- `cloudflared`'s release notes give the fingerprint of the unpacked program for a Mac. The tested list
  has the one of the `.tgz`, which is what comes down. They differ, and both are right.

## Decided

- The tunnel speaks plain HTTP to Traefik's `cfweb` door. Cloudflare already ended the TLS.
- `proxyIngress` sends everything to Traefik, which then chooses. A new app does not restart the tunnel.
- **On a Mac the wall around `cloudflared` is by port**, with `sandbox-exec`: port 7844, name servers and the
  front's socket. Open stays a device at home that listens on 7844, and the home's name server;
  `Report.wall` says so to the person. Its language knows no addresses, and Apple calls it deprecated: if it
  goes, nothing starts. Not taken: the packet filter "is not API" (TN3165), the App Sandbox knows no
  addresses, local network privacy lets every launchd daemon through (TN3179), and a Network Extension
  content filter needs a system extension that a person allows. A whole wall later: the small Linux of a
  Mac, with the wall it has on a Linux.
- **On a Linux it gets 512 MB and no swap** (`MEMORY`, `agent/src/os/linux/way_in.rs`): a flood of visits ends
  it and never an app, and the agent starts it again after a pause that grows. A Mac has no such limit: launchd
  takes one for a job and does not hold it.
- **"Lead to this computer" is said only once an address was opened from outside** (`way_in::opened`). A line
  to Cloudflare is "connected": it stands with other rules, a silent front or a deleted name too.
- **An address on the internet** (`agent/src/controller/address.rs`): the home writes its row before a computer or
  Cloudflare hears of it. Its look at each computer closes what has no row, and opens nothing: so `way-in start`
  by hand, in a home, is undone within minutes. "No address leads here" is a word of its own in the message,
  because a missing field reads as `None` too, and `agree(None)` deletes a key that only a new sign-in brings
  back. `gone` and `agree` can wait minutes for the program to end: never on the thread that reads the line.

## Waiting

- Give the sign-in with Cloudflare its client (`[controller.cloudflare]`, `client` and `rights`), and make it the default. Without it no page offers an address. Waits for: the operator. Since: 2026-12-30.
  What only a try at the real Cloudflare can tell is in the header of `agent/src/controller/cloudflare/sign_in.rs`.
- Let people depend on the way in from the internet, with the signed list published (`LIST_PUBLIC_KEYS`, `agent/src/node/tested.rs`). Waits for: the operator. Since: 2026-12-30.
  Until then **nobody may depend on it**: the list has no key, so a mended `cloudflared` reaches a computer only with a new release of the agent.
- Let an app on a Mac have an address: `TRIED` in `agent/src/os/macos/way_in.rs` becomes true, and until then `keep` refuses. Waits for: the operator. Since: 2026-12-30.
  The port wall has to be seen to hold on a real Mac first (`way-in start ID --untried`).
