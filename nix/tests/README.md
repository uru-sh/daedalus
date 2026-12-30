# Checks

What `nix flake check` proves (locally and in CI on every push). The hosts are
evaluated, never built; `host-scripts` runs the root verbs' scripts in the sandbox
and `agent-scripts` builds them, which is when shellcheck runs.

| Check | Proves | Reads |
|---|---|---|
| `checks.example-host` | The example host evaluates as a whole NixOS system â its `site.json` and non-empty `nodes.json` read by `platform/site.nix` â and every `apps.json` entry, at a version `registry-lib.nix` accepts, maps through `mkApp` | `example-host/` (`example-host/default.nix`) |
| `checks.all-modules` | The same host with every catalog module on still evaluates, and its webhook, builds and deploys stay on without a database of the control plane's own; each integration's tools have a gateway key of their own | `example-host/` + `all-modules/leaves.nix`, `deploy-platform.nix`, `mcp-tokens.nix` |
| `checks.daedalus-minimal` | What `init` writes for a new machine, with its default answers, evaluates as a whole host: the files come from the command itself, and only the modules the control plane does not start without are on, so nothing reaches into one a host may leave off | `agent/init/` + `daedalus-minimal/` |
| `checks.names` | What Daedalus is called is written once: the manifests, plists, workflows, scripts and pages that cannot read `agent/names/names.json` say what it says, and no other file spells an address or an Apple identifier | `agent/names/`, `names/places.json` (`names/check.sh`; `where` prints every place) |
| `checks.enrollment` | Joining is on wherever the control plane is, with nothing set for it: the authority, the first start, the MCP token family. The VPN broker comes with wg-easy alone, LAN discovery only where the box is the LAN's DNS and DHCP server; the host commands pass shellcheck | the three hosts above (`enrollment.nix`) |
| `checks.plan` | The plan: from `plan.json` (which the resolver's own test writes and the agent reads), a field or version a runner does not support is refused, NixOS renders secrets and limits, a folder is where `places.json` says (the agent reads the same cases), a person's folder is never made, who can open an app and what is at each name come from the rows, and a whole host runs the resolver and builds what its plan says or stops | `nix/lib/plan/`, `nix/platform/homes.nix`, `nix/platform/runner/` (`plan.nix`) |
| `checks.parts` | An app of three parts on a real host: one unit each, a network nobody else is on and the guard on it, one door, the order, when each is ready, its arguments and its time to stop. The two scripts behind it run in the sandbox: whether a part answers, and who gets an init process | `parts/modules/board/`, `nix/platform/parts/` (`parts.nix`, `parts.sh`) |
| `checks.front` | One app at a time may leave the proxy for the agent's own front (`fleet.front.apps`): it is gone from the proxy, the DNS and the sign-in, answers on this computer behind a guard, and no other container changes but the two that watch the proxy's addresses. With none named, nothing is there. An app that is open to others, or that the proxy tells who came, is refused | `parts/modules/board/`, `nix/platform/front/` (`front.nix`) |
| `checks.apps-user` | On the host `init` writes, every container and rendered secret belongs to `uru-apps`, which has no shell, password, key or other group; a host that names no account keeps them under the person | `nix/platform/apps-user.nix` (`apps-user.nix`) |
| `checks.apps-gone` | Of an app whose folder is gone the cache and the images go at the next switch, and its data stays: the script, run in the sandbox, leaves an image another app has, a cache that is a link, that somebody else's folder or another disk is in, and tries again what could not go. A real host tells it only of apps it knows | `nix/platform/apps-gone.nix` (`apps-gone.nix`, `apps-gone.sh`) |
| `checks.made-secret` | A secret the computer makes for an app is made once: the start script, run in the sandbox and cut before and after every step, keeps what it finds, notes it, and stops the app when a noted value is gone. A real host's app asks it at every start | `nix/lib/plan/assets/made-secret.sh` (`made-secret.nix`, `made-secret.sh`) |
| `checks.named-values` | A value with a secret in it is filled in at the app's start, in memory: the start script, run in the sandbox, writes the variables and files, uses a new value the next time, and stops the app at a secret that is empty or that a file cannot hold, without printing it. A real host's app that names some has them in its files alone, not in its unit | `nix/lib/plan/assets/named-values.sh` (`named-values.nix`, `named-values.sh`) |
| `checks.container-names` | No file of the catalog names a container of another app: every need is an offer, code reads who makes it from `fleet.offers` and only for one it needs. A catalog that breaks each rule is refused | `nix/modules/`, `all-modules/` (`container-names.nix`, `container-names.sh`) |
| `checks.page-shadows` | A host page or slice that would take an engine page's place is refused by name; a host module drawing its own tab, or joining one, is not | `example-host/` (`page-shadows.nix`) |
| `checks.tested` | A version gets into `nix/tested/list.json` only after a day in the server's lock and an hour of healthy running, with the size of every build; a private image never does; a host's own pin stands over the list. No other file of the repository writes one of these versions: a new home’s first apps are read from the list. What signs the list writes what the agent reads | `tested/test.sh`, with a lock, a podman and registries made up there; `tested/once.sh` over the whole tree; `tested/sign-test.sh`, with keys made for it |
| `checks.tools` | What `site/tools.json` puts on this computer is on everyone's PATH, in that version, from the address in the tool's file and held to the list's fingerprint; a list that names a tool the engine has no file for, or has no fingerprint, is refused. `nix build .#tools` builds the real ones | `agent/tools/files/`, `all-modules/tools.json` (`tools.nix`) |
| `checks.host-scripts` | The root verbs' scripts, run in the sandbox against temp git repos with nix, nixos-rebuild, curl and gpg stubbed: `site_commit` commits only the files it names; an Apply whose build fails restores its files and never switches; `as_operator` under a unit that is not root runs the command itself, never setpriv | `nix/stacks/daedalus/host/` (`host-scripts/test.sh`) |
| `checks.agent-scripts` | Every host agent script mkAgent assembles from `nix/stacks/daedalus/host/` (and each app's deploy script) passes shellcheck: the scripts are BUILT, which is when `writeShellApplication` runs it. Only the scripts; their runtime inputs come from the binary cache | `example-host/` with the builder on (`agent-scripts/`) |
| `checks.host-helper` | A host written with `lib.mkHost`, with folders of its own modules and settings, evaluates, and the owner's own settings win | `mk-host/`, `example-host/` |
| `checks.root-verbs` | The example host's root verbs hold every assertion, and a verb whose unit is not there, is started by something else, or is no oneshot, is refused by name | `example-host/` (`flake.nix`) |
| `checks.manifest` | An app's `module.json`: each word is refused where it makes no sense, with the words the agent's own reader uses | `manifest.nix`, `manifest-refusals.json`, `part-refusals.json`, `name-refusals.json` |
| `checks.folders` | An app nobody here has heard of is a folder put among a home's own, and it runs with nothing else changed; a wrong folder and one that is gone are a sentence each, and stop nobody. What somebody else has (a container, an address, a database, a data folder, a network, a sign-in, a secret) is refused to a folder that is on, and a folder that is off stops nothing, whatever its name. One that is told who came needs no other line, and its network stays the same | `folders.nix`, `folders/`, `folders-wrong/`, `folders-ours/`, `folders-met/`, `folders-taken/` |
| `checks.module-policy` | A setting in `site/modules.json` reaches the module's own option, or the platform's, and also when the module is off; one that is not here is said, and stops nobody | `nix/platform/site.nix` (`module-policy.nix`) |
| `checks.image-lock` | A pin in `images.lock.json` becomes one image reference; one with a bad fingerprint, tag, address or an unknown field is refused | `nix/platform/lib/image-lock.nix` (`image-lock.nix`) |
| `checks.storage-policy` | `storage.json` becomes the folders, datasets and copies of the host, and a wrong one is refused | `nix/platform/lib/storage-lib.nix` (`storage-policy.nix`) |
| `checks.node-bindings` | Which computer answers what in `nodes.json` comes back out as the file holds it, an older file is still read, and one the writer would never write is refused by name | `nix/platform/nodes.nix` (`node-bindings.nix`) |
| `checks.network-groups` | Who shares a network with whom, who owns it, and which combinations are refused | `nix/platform/lib/network-groups.nix` (`network-groups.nix`) |
| `checks.network-runs` | What an app asks to reach becomes an address and a network, and what is missing is named | `nix/platform/lib/network-runs.nix` (`network-runs.nix`) |
| `checks.network-allocations` | Numbers and ports nobody chose are given out without a clash, and a VPN exit gets no port of the host when it needs none | `nix/platform/lib/allocations.nix` (`allocations.nix`) |
| `checks.exit-placement` | Which way out each app takes, what a move restarts, and a move that names nothing real is refused | `nix/platform/lib/exit-placement.nix` (`exit-placement.nix`) |
| `checks.http-policy` | Who may open an app and who signs them in: each choice a host may make, and each it may not | `nix/platform/lib/http-policy.nix` (`http-policy.nix`) |
| `checks.http-paths` | An app's names and paths become routes of the proxy, and two that would answer the same address are refused | `nix/platform/lib/http-paths.nix`, `http-claims.nix` (`http-paths.nix`) |
| `checks.inbound-sockets` | A port an app opens is opened in the real NixOS firewall, on the right side alone, and a clash is named | `nix/platform/inbound.nix` (`inbound.nix`) |
| `checks.tunnel-ingress` | What the Cloudflare tunnel lets in is what was published, and nothing beside it | `nix/modules/cloudflared/ingress.nix` (`tunnel-ingress.nix`) |
| `checks.namespace-fence` | The rules of a fenced network: who may join, what each may reach, and rules that contradict are refused | `nix/platform/lib/fence.nix` (`fence.nix`; run for real by the proof `fence`) |
| `checks.workload-policy` | An app that has to go through a proxy, or have no network, gets that on a whole host | `nix/platform/lib/forward-proxy.nix` (`workload-policy.nix`) |
| `checks.bridge-audit` | Networks as podman has them are compared with the ones asked for, and what is missing is named | `nix/platform/lib/bridge-audit.jq` (`bridge-audit.sh`) |
| `checks.proofs` | Every test in a virtual computer has its row in `proofs.json`, and every check of the flake its row here | `proofs.json`, this file (`proofs.nix`) |

`checks.formatting` (nixfmt, statix, deadnix) is defined in `flake.nix`.

## Proofs: whole virtual computers

`proofs.json` is the one list of what runs in virtual computers, or on real ones by hand. This table
is written from it (`./dev fix proofs-table`).

`./dev prove` shows when each last worked, `./dev prove <name>` runs one on the commit you are on
and writes the result on it as `proof/<name>`; `--here` tells nobody. It needs Linux with KVM and
nix, one runs at a time, and the first build of each downloads its images. A release waits for
those marked so. GitHub runs the ones that are due each night (`.github/workflows/proofs.yml`).

To add one: a package `vmtest-<name>` in `flake.nix` and a row `<name>` in `proofs.json`, or, for a
script, a row with `run`, or, for what takes a person, a row with `byHand`.

<!-- proofs -->

| Proof | Shows | Again after | A release waits |
|---|---|---|---|
| `two-computers` | The page "Two computers in ten minutes", every step of `website/src/data/two-computers.json` in its order: two computers and a phone, the page's own words pressed and read in a browser, with the time. A step added, dropped or moved on one side alone fails. | 7 days | yes |
| `first-minutes` | Somebody's first ten minutes on a Linux where Daedalus was just installed, in a real browser: Start here, an owner with a passkey, an app, the app on a phone. Ten times, each from an empty disk, with its time. | 7 days | yes |
| `install` | The installer on the systems as Ubuntu and Debian publish them (`install-vm/`), beside a home that has no way out. Needs the network, podman and 15 GB of disk; the script's first lines say what it tries. | 7 days | yes |
| `packages` | The packages of the system that apps and models need, put on by install.sh and taken off by `uninstall`, in containers of Ubuntu and Debian: beside a person's own packages and settings, with a package that will not go, another program at work, and the power cut on the way in and out. Needs podman and the network; about five minutes. | 14 days |  |
| `remove` | Daedalus put on a clean Debian and taken off again, the whole computer compared before and after: files, jobs, accounts, programs, mounts, firewall and network. With an app that runs, with the data kept and found again, with a planted link, a broken service, a read-only disk and the power cut. And one app nobody has heard of: its folder put in and taken out again, and nothing is left but what it kept. | 7 days | yes |
| `way-in` | The way in from the internet on a clean Debian: `cloudflared` runs under its own account, reaches the front and Cloudflare, and no other address by IPv4 or IPv6: not of the computer, its home or the rest of the internet. Where the system makes no wall it is not started. Killed it comes back, a copied disk opens nothing, and with the last address or `uninstall` its program, key, unit and account are gone. | 14 days |  |
| `folder` | The same folder in a home on NixOS, with the units the host makes of it: put in it runs, taken out it leaves what it kept and nothing else, put back it finds that. | 7 days | yes |
| `without` | The product built and its checks run with every app's folder taken out and one that nobody has heard of put in: the guards, the agent, the pages, the website and the Nix checks. When that fails, once for each folder alone, so that it says which one something needs. Needs podman and nix; one round is as long as those steps of `./dev check all`. | 1 days |  |
| `put-app` | Memos, with its database and its secret, put on another computer: a real home, a real agent and the real images. Opened by name, taken off and deleted, with the power cut on both sides. | 7 days | yes |
| `first-start` | The real controller unit over empty directories: a first owner, an authority record and a working MCP token with no command run by hand, then each missing part and an older database refused. The shortest of them all. | 7 days |  |
| `first-minutes-stopped` | The first ten minutes with something going wrong at each step (a window closed, the power, the network, a full disk, two windows), with somebody else on the network who wants the home first, and on a computer that has a home. | 7 days |  |
| `first-minutes-nixos` | The first ten minutes on the server `init` writes; only `nixos-rebuild` is a stand-in. It ends with an app that got out of its container: it is `uru-apps`, and reads neither the owner's home, the settings nor a key. | 7 days |  |
| `first-minutes-models` | Two computers: the chat of the first is answered by the model of the second, which is then refused, asleep, without that model and cut from its power half way. A recording of the network holds neither a question nor an answer. A program stands in for the model server. | 7 days |  |
| `phone-away` | A phone opens an app from another network, in a home with no domain and no tunnel: by the relay alone, then with the phone's app and the home started again, and at home once more. Every packet is recorded at both ends and at the relay, and nothing said can be read. | 7 days |  |
| `older-computer` | A computer with agent 0.50.0, as it was released, in a home on a server: its models answer before, while and after it is updated, a recording says when its questions could be read on the way, and once updated they never can again, not even if it goes back. | 7 days |  |
| `real-life` | What a computer meets in years, with the home and app of `put-app`: each part killed, an app that keeps crashing, both disks really full, nine hours asleep and another network, and the power cut on both sides while an app is put there and settings are saved. | 7 days |  |
| `parts-nixos` | An app of three parts as the host's own units: in order, each part killed, the power cut at each step of the start, a part that never answers, another app that tries to reach one, and the removal. | 7 days |  |
| `parts-agent` | The same app in the agent's podman. The page is opened at its name, and another user and another app's container are refused. | 7 days |  |
| `copy` | A copy first: a small app with a Postgres, and versions of it that change its table. One that does not start leaves the version before with all it had; so does the power cut while it is copied, while the new version changes it and while the copy goes back, and the agent killed on the way. A disk with no room for a copy, and a person who goes back. On ext4, and without the power cuts on a file system that copies at once. | 7 days |  |
| `front` | An app that left the proxy: the control plane's user gets to it, and no other user, no other app's container. | 7 days |  |
| `folder-disk` | An app's folder on a throwaway disk, once under NixOS and once under the agent. The app waits while the disk is away, is another one or has lost the folder; nothing is made in its place, and it starts when the disk is back. | 14 days |  |
| `engine-update` | The update of the engine as its button starts it, on a disposable server: the switch, a control plane that does not come back, and the way back to the version before. | 14 days |  |
| `container-unit` | The unit every container has: it starts without root, comes back by itself when killed or gone, and stays stopped when stopped. Worth a run after nixpkgs moves. | 30 days |  |
| `hung-restart` | A restart that a program holds up is forced after five minutes, a program that is only slow is waited for, and the limit arrives with a switch that restarts nothing. | 30 days |  |
| `fence` | A fenced network of its own: who may join it, and that it comes back after its owner fails. Run it before changing the owner. No request leaves the computer. | 30 days |  |
| `exit` | A way out over WireGuard with a DNS resolver, both disposable: source addresses, bridge names, peer ports, control and metrics before and after the tunnel is lost, the exporter restarted and the network renewed. Its storage is a stand-in: check real databases and object stores apart. It pulls images by digest; compare both in `exit-vm/default.nix` with what your server runs. | 30 days |  |
| `exit-move` | An app without ports moved to another network under the real NixOS switch. | 30 days |  |
| `wg-dns` | The WireGuard server on a fresh install, and that its clients find names through it. | 30 days |  |
| `observe` | The count of routed IPv4 traffic, traffic outside the list, what stays on one bridge, and gaps in the samples. | 30 days |  |
| `meet` | Two computers join by a code and talk, each behind its own router, with the meeting server between them: easy routers, hard ones, ones that drop UDP, and ones that change their mind. Needs podman. | 30 days |  |
| `tunnel` | The agent's tunnel against a real wg-easy: only the allowed ports answer, and a deleted client gets no handshake. Needs podman. | 30 days |  |
| `mac`, by hand | A real Mac as the first computer. | 30 days |  |
| `iphone`, by hand | A real iPhone that joins a home. | 30 days |  |
| `ubuntu`, by hand | A real Ubuntu as the second computer. | 30 days |  |
| `windows`, by hand | The installer on a real Windows PC. | 30 days |  |

<!-- /proofs -->
