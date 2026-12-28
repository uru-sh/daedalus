# Pi-hole

DNS and DHCP for the whole network, as a NixOS service, not a container. Everybody in
the house notices a restart.

## Traps

- **When it is down, the server itself has no DNS**, because it asks 127.0.0.1. Connect
  by address, not by name, then `systemctl restart pihole-ftl`.
- **Every container is the same client.** Their questions arrive from 127.0.0.1, so all
  of them and the server share one allowance (`dns.rateLimit`). One container that loops
  uses it up for everybody. The answer is then `REFUSED`, which does not look like DNS:
  Go programs say `server misbehaving`, and every app behind the sign-in says `Failed to
  exchange auth code`. Look for `Rate-limiting 127.0.0.1` in `/var/log/pihole/FTL.log`.
  Find the client before touching the limit: changing it restarts DNS.
- **Its log is a file**, `/var/log/pihole/FTL.log`, not the journal. `pihole.log` beside
  it holds every name every device asked for: it stays private and never goes to Loki.
- **Never send it a HUP in its first 30 seconds.** It has no handler yet and dies, and
  DNS with it. `pihole reloaddns` is a HUP. A unit that reloads it checks how long it
  has run, and a change that restarts it must not also signal it.
- **A green rebuild does not prove DNS.** After any change that touches it:
  `systemctl is-active pihole-ftl && getent hosts pihole.<baseDomain>`.
- **What is added in its page is lost on a new install.** It lives in
  `/var/lib/pihole/gravity.db`. A record that must stay goes in `fleet.dnsHosts`.
- **A computer that runs the agent gets no record here.** Its name follows its MAC
  through a file the control plane writes (`nodes-dhcp`, read as `dhcp-hostsdir`). A MAC
  that is also in the encrypted reservations must not be written there again.

## Decided

- No password of its own. The page is behind the sign-in and :8080 is closed to the
  network. The price: any container can read the query log and pause blocking. Pi-hole
  cannot protect the API and leave the page open.

## Hacks

- `pihole.toml` is forced to be a link into `/nix/store`. Restoring a backup from its
  page ignores `misc.readOnly` and would overwrite the file.
- `/etc/.pihole` and a step before each start bring `gravity.db` to the current schema.
  The NixOS module does not, and with an old one blocking is off while names still
  resolve.
- FTL 6.9.1 is built here when nixpkgs has an older one: it fixes a crash that anybody
  who reaches the page can cause (GHSA-x9cg-8x46-m9cp). It switches itself off
  when nixpkgs catches up.

## Waiting

- Delete the block that builds FTL. Waits for: 2027-02-01. Since: 2026-12-28.
  Look whether nixpkgs has 6.9.1.
