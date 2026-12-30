# A network for each app

Every app has a network of its own, so `internet: false` is held and no app reaches another by
name or address. How it works is the header of `own-networks.nix`; the agent does the same in
`agent/src/node/containers/` (`render.rs`, `runner.rs`).

## Traps

- **`podman network disconnect` cuts every connection the container has**, on its other networks
  too. On the door that is everybody. Nothing here calls it: whoever has to leave a network leaves it
  at its next start. `podman network connect` cuts nothing.
- **A datagram gets into an `--internal` network from any other one.** Podman closes the way out and
  carries it in, with the network's own first address as its sender, so neither `rp_filter` nor a rule
  about who sends it helps. The two rules of `shut.sh` do, and they go with the last container.
- **A visit through a published port comes from the door's own address or the network's first one.**
  That is why `fromClosed` excepts both: without it the whole home would be taken for a closed app.
- **An app's calls are said, not guessed.** `asks` is checked against its environment and its command
  only. A call that is in a file, or that a person typed into the app, is not seen: it stops when the
  networks are turned on, with a name that is not found.
- Where a container runs is in `ownNetworkPlan`; `networkRuns` and `networkPlan` are what was
  declared. Read the first for who meets whom.
- In podman's own network `/run` is another one: a program is named there by its whole path.

## Decided

- **The door's unit names no app.** An app that comes or goes must not restart it, and the list at
  `/etc/daedalus/own-networks` is read by the scripts, not by a unit.
- **A door that cannot join still starts.** The ways in are on its first network. An app without its
  door is one app; the other way round nobody gets in.
- **Two apps that ask each other have a closed network of the two** (`link-<a>-<b>`). On the network of the
  one that asks, all those it asks would meet each other.
- **An app that is held back asks the door for the sign-in and nothing else.** It is on the door's
  network, and the door has every page of the home.
- An app that has the internet can open the home's pages as any visitor can, and what this computer
  answers to its own network. Apps behind one VPN exit share its network with each other.
- Who watches an app (Prometheus) is on its network, and can be reached from it.

## Waiting

- Delete `fleet.ownNetworks` and the shared networks of the apps, so there is one way. Waits for: 2027-02-15. Since: 2026-12-29.
  Only when no home has it off any more.
