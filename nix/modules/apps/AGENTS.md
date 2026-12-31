# The apps platform

Runs the apps we write ourselves: one entry in the home's `site/apps.json` becomes a container, a
page, a database, a bucket, a sign-in and a deploy loop. How a push becomes an image is in
[BUILDS.md](../../../BUILDS.md).

## Traps

**The registry**

- **Never edit `site/apps.json` by hand.** It is written from the control plane's store. The app
  then shows as changed, and the next Apply writes over it.
- **A new app does not exist for Nix until it has an image** (`awaitingImage`). Without that mark
  its container could not start, the switch would fail and the Apply would undo itself. Its first
  build needs no Apply; one Apply afterwards makes everything at once.
- What the first start needs from the home's files, the secrets and the logo, must be committed
  before the app is created. The page's own secrets editor knows an app only after that Apply.
- **An app's secrets have no switch.** The file `site/vault/apps/<name>-env.sops` is the switch, and
  its value reaches the app at the next rebuild.
- A new name moves the address and nothing else: container, database, vault file and repository
  keep the entry's key. For a moment sign-in fails, until Pocket ID knows the new address. Keep the
  old name in `hostnameAliases` until the new one works.
- After the mail password changes, restart each app that sends mail.

**Deploys**

- **A bad image keeps running.** An image that does not answer in 90 seconds stays, and its deploy
  unit stays `failed`. Nothing goes back by itself. To go back, pin the older `sha-` tag.
- **Restarting an app does not fetch a new image**, and neither does a rebuild. Only the deploy does.
- An app at stage `off` has no address, so its deploys are not checked.
- `/var/lib/app-deploy/<name>` has the last result. A `<name>.pull` beside it means that images
  cannot be fetched: look at the registry and the builder. There is no password in that path.

**Builds**

- `.tool-versions` wins over every other place that names a version, without a word.
- `exclude` in `railpack.json` hides a file from the checks as well as from the image.
- The image holds only what `deploy.inputs` names. Setting it drops the list Railpack made, so copy
  that list first. Naming a provider's own step in `deploy.base` makes a circle.
- A plan that names `secrets` is refused: the builder has none to give.
- Restarting `buildkitd` kills every build that is running.

**Tasks and limits**

- A task's `schedule` is a full date expression. `hourly` and `daily` are refused: they fire on the
  hour, together with everything else.
- A task's `id` becomes the name of a unit that root starts, and its `command` is a list of words,
  never a shell line. Do not loosen either check.
- **`--memory` alone kills at twice the number.** `--memory-swap` is memory and swap together, and
  podman takes twice the memory when it is missing. Always give both. Equal, nothing of it is
  swapped (`memory.swap.max` is 0, looked at with podman 6.2 and crun 1.31). For an app here and one of
  the catalog the number comes from one place, `lib/plan/memory.nix`: half as much again where all that
  swaps is compressed memory.
- Limits work only because systemd hands `cpu io memory pids` to the account that runs the
  containers. If it does not, podman takes the flags and nothing is limited:
  `cgroup.controllers` of its `user@<uid>.service` says which.

## Decided

- Every app listens on port 3000 and has no disk of its own: records in Postgres, files in its
  bucket. The container's own files go at the next deploy.
- The control plane is not an entry here. An Apply that broke it would take away the page that undoes it.
- No limits unless somebody sets them. A limit nobody remembers is an app that dies at night.
- The build starts the deploy. The timer of two minutes only catches one that was missed.
- The deploy uses `setpriv`, not `sudo` or `runuser`: those write to the log at every tick.
