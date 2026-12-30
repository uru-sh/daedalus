# A network for each app

With `fleet.ownNetworks` (off unless a home turns it on), every app has a network of its own, so
`internet: false` is held and no app reaches another by name or address. How it works is the header of `own-networks.nix`; the agent does the same in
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
- **Every network gives each container an IPv6 address too** (`fe80::`), and an app finds the door's by
  asking around. A rule that names only the networks' ranges is open there: `fromClosed` has them all.
- **Traefik puts its own route to `/metrics` before every rule**, whatever the priority. It is told not to
  (`manualRouting`), and ours comes after the rule for closed apps.
- **The door reads a new rule up to two seconds after it is written**, and in two steps if two files came.
  A closed app that came was served every page meanwhile. So its start waits until the door refuses it,
  and the rule's file is the last one copied (`zz-`).
- **A second network with a way out takes the first one's place** in a container that joins it: the door
  went outside through an app's network. `--opt=metric=200` on `out-<app>` keeps its own way.
- **The label `daedalus.own` says "goes when this is off".** Only what is made for this may have it: an
  `iso-` or `parts-` network is needed either way.
- **An app's calls are said, not guessed.** `asks` is checked against its environment and its command
  only. A call that is in a file, or that a person typed into the app, is not seen: it stops when the
  networks are turned on, with a name that is not found.
- **Two networks may draw one range** (`lib/usual-subnet.nix`): with sixty apps, about one home in five. The
  build stops and says what to write.
- Where a container runs is in `ownNetworkPlan`; `networkRuns` and `networkPlan` are what was
  declared. Read the first for who meets whom.
- In podman's own network `/run` is another one: a program is named there by its whole path.

## Decided

- **The door's unit names no app.** An app that comes or goes must not restart it, and the list at
  `/etc/daedalus/own-networks` is read by the scripts, not by a unit.
- **The door starts as its unit says, then joins.** The ways in are on its first network. With the
  apps' networks in its command, one app with the door's address, or one network of an old range, kept it
  from starting. 40 networks take about 3 seconds; the first page opens before that, and an app that
  comes meanwhile is joined too.
- **Beside a closed part, whoever comes only for the open parts comes to `out-<app>`**, and the closed one
  never meets them. The door, the database and those who read numbers are placed by the same rule.
- **Two apps that ask each other have a closed network of the two** (`link-<a>.<b>`). On the network of the
  one that asks, all those it asks would meet each other. The dot is in no app's name, so two pairs never come to one network.
- **An app that is held back asks the door for the sign-in and nothing else.** It is on the door's
  network, and the door has every page of the home.
- An app that has the internet can open the home's pages as any visitor can, and what this computer
  answers to its own network. Apps behind one VPN exit share its network with each other.
- **Whoever comes to an app can be reached from it**, on every port: what watches it, the database, the
  app that asks it.
- **An open part can carry for a closed one.** They meet on the app's own network, so an app whose parts
  work together is only as closed as its most open part.
- **An app that takes the door's address on its own network loses its own page**, until it lets go and
  the door, or that network's unit, is started again.

- **What the door refuses is asked by a name, not from the app's range.** The rule's file refuses the host
  `10.1.2.0` to anybody, for each closed range, so whether it is loaded can be asked without an address of
  that range. The units do not wait for the unit that copies the rules: a `requires` would restart the
  app at each new page of the home.
- **A door that is not there keeps no closed app from starting**, after 30 seconds. It reads its rules
  before it serves a page.

## Waiting

- Turn `fleet.ownNetworks` on by default. Waits for: 2027-02-01. Since: 2026-12-30.
  Turning it on restarts the door, the database and every app once, so no update does it by itself. First one home runs with it for two weeks.
- Delete `fleet.ownNetworks` and the shared networks of the apps, so there is one way. Waits for: 2027-02-15. Since: 2026-12-29.
  Only when no home has it off any more.
