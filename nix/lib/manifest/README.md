# Application workloads

Every catalog app has one manifest, including apps that are switched off.
The manifest owns stable run IDs, component references, mount identities,
literal settings and service intent. Keep credentials, machine paths, selected
image versions and addresses in the site or runtime.

* A new application is a folder with an `app.json`, not one of these. Publication
  still needs site policy.
* An app that is a folder with an `app.json` is not described here: its words are
  the contract's, `agent/folders` reads them, and `folder.nix` hands NixOS the same
  plan. This page goes with the last `module.json`.
* An app whose folder holds a manifest and no Nix is data: the resolver below
  builds it from its words, listed under "The words".
* A native entry must declare its required effects with reasons, and runs
  only on NixOS. Shelfmark shares the VPN exit's network; Factorio uses native game hosting. A native-only service can declare
  system units without inventing an always-running container.
* Choose one component source per run. A pin references the site's existing
  update record. A build names a local image built by the host. A run's
  journal is the corresponding Podman unit. Native services and timers
  use their declared unit IDs. Scheduled jobs report completion separately
  from HTTP readiness.
* The appRun module argument resolves pins, literal environment and ordered
  mounts from managed state or named data roots. Host adapters supply
  generated files, runtime sockets and device mounts. Declare these targets
  and modes too. Keep host ports and private network allocation in the
  existing network plan. Route auth describes the proxy gate only. A value
  of none can mean the app handles authentication itself.
* An integration reads something on the owner's machines (a game, a player).
  What it is stands in its `app.json`, and what data cannot say in `code/`: the
  reader the agent runs (`reader/`), what the home does with it (`home/`), the
  shapes both share, its page (`page/`), and in `code.json` the systems it runs
  on, the name of its connector and its tables. An older one has a
  `module.json`, `machine/`, `controller/` and `page/` instead,
  whose `agent`, `tools` and `keeps` say what `code.json` does. A detail table
  names whose detail it is, for how many days it is kept, and the field of its
  owner that counts it. A reader may name the game's window
  (`Window`): the shared taker then sends its picture, and any page or tool of
  the module reads the newest one.
  Nothing registers it: a build finds `mod.rs`, `actions.rs` and `datasets.rs`
  (`agent/found.rs`). Only a folder that comes with Daedalus may have `code/`,
  and a guard counts those that bring code: the number only falls
  (`agent/guards`, `code_folders`).

Before rendering, compare required effects with target support using
the reader's unsupported function. An empty difference alone cannot prove
runtime compatibility. Check storage ownership, private reach and the actual
runtime separately. No Compose support is implied.

Run the site tests and flake checks. The example host exercises the public
catalog. Config repositories can also call lib.checkAppWorkloads on their
evaluated host and an evaluation enabling disabled apps. This compares
ownership in both directions, including helpers, routes, probes, database
and secret references. Pass PRIVATE_MODULES to the tests of `agent/plan` to
validate a separate directory of manifests without copying it into the engine.

## The words

A word joins the manifest when two apps need it; what one app needs stays in
its Nix file. There are no loops, and one condition:
a run with `when` is there only while that optional need is met, or while the
answer to that yes/no setting is yes. Its folder stays either way. A setting is
never renamed: an answer is kept by its name, and under another one the app's
own default is back. The shapes are in
[schema.json](schema.json), what is refused in
[manifest-refusals.json](../../tests/manifest-refusals.json),
[name-refusals.json](../../tests/name-refusals.json) and
[part-refusals.json](../../tests/part-refusals.json).

`version` is the version of the words the file uses. A Daedalus reads every
version up to its own and refuses a later one before it changes anything. The
names below are version 2, an app of several parts version 3, and `private`
version 4; an older file stays as it is.

**`private: true`** is an app of one person: it runs only on that person's
computers, and what was entered for it is sent to no other. Without the word
it may run on any computer of the home.

**A value it cannot know** is asked for by its name, `@need.database.url@`, in
a variable (`environment`) or in a read-only file (`text`, or an `asset`).
Nowhere else, and only in an app with no code of its own (`native`). The list
is closed ([names.nix](names.nix), `agent/plan/src/names.rs`):

| Name | What it is |
| --- | --- |
| `app.url`, `app.<address>.url` | The app's own address, `https://…` with no `/` at its end. |
| `app.host` | The name alone. |
| `home.timezone`, `home.name` | The computer's time zone and its name. |
| `home.sign-in.url` | The home's sign-in; the app has a need for it. |
| `home.proxy` | The addresses a visit comes from. |
| `setting.<id>` | What the site chose; one value, not a list. |
| `secret.<id>` | The value of its `variable`. |
| `need.<id>.<field>` | What does the need: `url`, `host`, `port`. A database also has `user`, `password`, `name`; mail has `host`, `port`, `user`, `password`. `models` has a `password` too, the app's own secret, by which the home knows who asks, on a home where Daedalus itself passes requests to models on. There `url` is without `/v1`. |
| `need.<id>.on` | `true` while a need that is not required is met. |
| `part.<run>.host` | Another part of the app. |

There is no default. A variable that asks for a need or a secret the home does
not have is left out; a file may only ask for what is always there. In a file a
value has no quote, backslash or line break, or the app is not started. A value
with a secret in it is filled in when the app starts, in memory.

**A service** (`services.web`), beside its run, port, `healthPath` and reach:

| Word | What it says |
| --- | --- |
| `signIn` | `box`: the platform's gate, with `groups` (the setting that says who passes) and `description`. `own`: the app signs people in itself. |
| `isolated`, `subnet` | Only the proxy reaches it, on a network of its own with this range. |
| `open` | What passes the gate without a sign-in, because the app checks it: `prefixes`, `paths`, `headers`. |
| `signedInAs` | The `header` that tells the app who passed: always one `user`, the account a `setting` names, or the person's `claim` (`email`). Needs `isolated`. |
| `host` | The name the app asks for, when that is not its ID. The site can choose another. |
| `healthKey` | The probe's own key: `header`, `scheme`, and the `variable` the prober holds. |

**A run**:

| Word | What it says |
| --- | --- |
| `secrets` | Which of the app's secrets it reads, in order: a later one wins. |
| `limits` | `memoryMb`, `swapMb`, `cpus`, `pids`. |
| `waitsFor` | The need whose provider answers, on the `path` it offers, before this run starts; two minutes at most. |
| `waitsForSignIn` | It reads the box's sign-in once, at its start. |
| `dependsOn` | The parts that are ready before this one starts, the first time and after a power cut. |
| `ready` | When this part is ready: its `port` takes a call, or a GET of `path` there answers 2xx or 3xx. Without it, as soon as it runs. |
| `arguments` | The words for the image's own program, each as it is written: no shell reads them. |
| `stopSeconds` | How long it may take to finish, up to 120; 30 when it does not say. |

Every run gets, without a word: a small init process (unless the image starts
its own), no new rights, the home's time zone, logs, and up to 1 GB of shared
memory.

**An app of several parts** has a run for each. They share a network nobody else
is on, and know each other as `<app>-<part>` (the run named like the app is
`<app>`): write `@part.<run>.host@`. Only what `services` publishes has a door,
and only the part with the page may use another app. `localhost` is the part
itself, never another one. A part that dies starts again alone, so each one has
to survive the others' restarts: `dependsOn` is for a quiet start. A part that is
never ready fails the change after three minutes, and what ran before comes back.
[parts/modules/board](../../tests/parts/modules/board/module.json) is one of three.

**A need** (`needs.<id>`) is an offer, never another app's container: `offer` is
`database`, `mail`, `sign-in`, `models`, `films`. The one list of the names is
`agent/folders/src/offers.rs`; any other is one that two apps agree on. `missing: "block"` means required;
`degrade` means the app runs without it, and `reason` says what it does not do
then: "Ryot runs without mail. It cannot send reminders by mail." An app's
database is on the app's own computer, or there is no plan. A site's own
module may need one certain app (`module`); the catalog never does
(`checks.container-names`).

**What it does for others** (`offers.<offer>`): the `run` that answers, its
`port`, and the `path` whose GET says it is ready, as far as others use them.
`waitsFor`, `dependsOn`, a value's name and a listener's `exit` name the need, and get
the run from there. A module's own code reads `fleet.offers.<offer>`. The
platform itself does `mail`.

**A secret** (`secrets.<id>`) names a `source`, never a value. `entered` is
the sealed file `<app>/<id>.sops`; `required: false` lets the app run
without it, `restarts` restarts the app when it changes. `generated` is made
once on the box, `database` is the app's own database on the shared cluster,
`mail` the relay's password; each of the two goes with a need of that offer, and
is left out where a need that is not required is not met. A run reads one whole
(`secrets`), or a value names it. `variable` is the line that is meant:
`generated` and `mail` say it when a run reads them, `entered` when a value
names it.

**A resource** has at most one source. A folder says its `kind`, by what it
costs to lose it: `state`, the app is lost without it (a folder with a live
database file is this, however large); `library`, large files written once;
`cache`, the app makes it again. It never says where it is: that is the
computer's (`fleet.places`, `platform/places.nix`). `folder` names it, or a
part of one (`config/data`), where that is not the resource's own ID. `uid` and
`gid` own it. `owner` is the other app it is borrowed from; such a folder has
no `uid`, and is only read (`mode`: `ro`) where it is `state`. Without a `target` the folder is made and not mounted. Read-only files are `text`, `asset` (a file of the app's folder,
with the values it names), or `repository`
with `path` (one file of a public repository, at the commit the setting in
`option` names).

**The app itself**:

| Word | What it says |
| --- | --- |
| `clients` | Its clients at the box's sign-in: `callbacks`, `logout` and `launch` as paths on its web service, `groups`, and in `credentials` the run and the variables that receive the ID and the secret. |
| `calls` | What the control plane may GET from it, with whose key, and the fields that cross. |
| `scrape` | Its metrics: on the web service, or on a `run` and `port` nothing else reaches. |
| `dashboards` | A `file` of the app's folder and the `folder` it shows in. |
| `metricInputs` | The variable of a page and the reading that fills it. |

## The plan

The resolver ([agent/plan](../../../agent/plan)) turns the manifests and the
site's choices into one machine's plan: one JSON document with a version. It
holds images, folders, environment, addresses, health, limits, sign-in, route
and the names of secrets, never a value. A variable or a file's text that only
the machine can finish is a list of pieces: text, `secret`, `peer` (another
app's run and port) or `home` (`proxy`). What it cannot resolve it refuses,
naming the app and the field.

The command is `daedalus-plan`: choices in on stdin, the plan or the refusals
out. It needs no Nix. On NixOS, `platform/runner/runner.nix` gathers the
choices, runs it during the evaluation and reads the answer as
`fleet.plans.<machine>`, so there is no plan file to keep up to date.

A runner carries a plan out on its own kind of machine: check, apply,
observe, undo. NixOS builds a converted app from the document and nothing
else (`lib/plan/nixos.nix`), and `platform/runner/nixos.sh` is the only thing
that runs `nixos-rebuild`. A field a runner does not list in `supports` is
refused with its path before anything starts (`lib/plan/check.nix`; the agent
reads the same document in `agent/plan/src/document.rs`). A new field is added
in all three, in the resolver and in `tests/plan.json`.
