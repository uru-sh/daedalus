# A pin

One version of an app, a program or an image, by its fingerprints. There is one
format, and four files speak it:

- **The list of tested versions** (`nix/tested/list.json`). It is built into every
  Daedalus for its first day, and travels by itself after that.
- **The tools of a home** (`site/tools.json`, in the home's own repository).
- **The versions of an app's own folder** (`versions.json` beside its `app.json`), for an
  app that did not come with Daedalus.
- **The Linux of the Mac**, which is one thing on the list of tested versions.

A computer may be on a file like this for years. A word here never changes what it
means. The tests read the examples below, so they are right.

## The list

```json
{
  "format": 1,
  "made": "2026-12-28T10:00:00Z",
  "until": "2027-03-28",
  "things": {
    "notes": {
      "version": "3.5.2",
      "from": "ghcr.io/a-maker/notes:v3.5.2",
      "builds": {
        "linux-x64": { "digest": "sha256:1111111111111111111111111111111111111111111111111111111111111111", "size": 146000000 },
        "linux-arm64": { "digest": "sha256:2222222222222222222222222222222222222222222222222222222222222222", "size": 143000000 }
      },
      "data": "one-way",
      "comesFrom": "3.0.0",
      "notes": {
        "before": [],
        "new": ["Faster search", "Albums can be shared"],
        "of": 41,
        "all": "https://github.com/a-maker/notes/releases/tag/v3.5.2"
      }
    }
  }
}
```

| Word | What it says |
|---|---|
| `format` | `1`. A reader that finds another number leaves the file alone. |
| `made` | When, in UTC, always in this shape. Of two lists the later one counts. An older one never takes its place. |
| `until` | The last day it speaks for. After it nothing stops: the screen says there is no news. |
| `things` | By id: the pin's name for an app's image, the tool's id for a program. |

## A version of a thing

| Word | What it says | Not said |
|---|---|---|
| `version` | It starts with a digit. An image's is its tag from the first digit on. | It must be. |
| `from` | Where it is: an image's `repository:tag`, or a file's address. | The thing's own file says it: a tool's, or an app's `app.json`, and then the tag is the version. |
| `builds` | By system (`linux-x64`, `mac-arm64`, …): the fingerprint of the file, or of that system's own image, and what is downloaded, in bytes. `unpacked`: what it takes on the disk. | A system without a line has no build. |
| `data` | Whether the versions it may come from can open the data once this one has: `none` (it keeps none), `same` (they can), `one-way` (they cannot). | `one-way`. So is a word a reader does not know. |
| `comesFrom` | The oldest version that may move straight to this one. | Any. |
| `needs` | What a reader must know how to do. One that lacks a word leaves this version alone. | Nothing. |
| `notes` | What is new, for the screen that offers it: `before` (what to know first: all of it), `new` (the first few), `of` (how many there are) and `all` (the page with every one). An app's are its publisher's own lines, made short by `nix/tested/notes.jq`. | Nobody read them. |
| `before` | Earlier versions that are still of use, whole, the newest first. | None. |

A word a reader does not know is passed over. What must not be passed over goes in
`needs`: that is how the format grows without a new number.

## Which of two is newer

Piece by piece: 4.0.10 is after 4.0.9, and 1.2.0 after 1.2.0-rc.1. Two kinds of one
version (`3.1-slim`, `3.1-alpine`) are never one newer than the other. `3.5.2+1` is
3.5.2 built again by its maker: the same tag, another fingerprint.

What cannot be compared is left as it is, and nothing is ever put back.

## Each case

A version that opens the same data, so the one before can come back:

```json
{ "version": "0.10.2", "from": "docker.io/a-maker/game:0.10.2", "data": "same",
  "builds": { "linux-x64": { "digest": "sha256:3333333333333333333333333333333333333333333333333333333333333333", "size": 54000000 } } }
```

A version that must be reached by a stop. From 2.9.0 a computer moves to 3.0.4 first,
and then to 3.5.2:

```json
{ "version": "3.5.2", "from": "ghcr.io/a-maker/notes:v3.5.2", "comesFrom": "3.0.0",
  "builds": { "linux-x64": { "digest": "sha256:1111111111111111111111111111111111111111111111111111111111111111", "size": 146000000 } },
  "before": [
    { "version": "3.0.4", "from": "ghcr.io/a-maker/notes:v3.0.4",
      "builds": { "linux-x64": { "digest": "sha256:4444444444444444444444444444444444444444444444444444444444444444", "size": 140000000 } } }
  ] }
```

A version that asks for something new of Daedalus. One that does not know the word
stays on the version before, and says it needs a newer Daedalus:

```json
{ "version": "18.1", "from": "docker.io/library/postgres:18.1", "comesFrom": "17.0", "needs": ["convert"],
  "builds": { "linux-x64": { "digest": "sha256:5555555555555555555555555555555555555555555555555555555555555555", "size": 150000000 } },
  "before": [
    { "version": "17.7", "from": "docker.io/library/postgres:17.7", "data": "same", "comesFrom": "17.0",
      "builds": { "linux-x64": { "digest": "sha256:6666666666666666666666666666666666666666666666666666666666666666", "size": 149000000 } } }
  ] }
```

The Linux of the Mac, a file and not an image. `linux-2` is how the agent and the image talk.
`linux-3` is for an agent that brings over what apps kept under an older one (`src/os/mac_linux.rs`);
0.5.4 and 0.5.5 do not know that word, and take the version before:

```json
{ "version": "4", "from": "https://example.org/mac-linux-v4/linux-arm64.tar.xz",
  "data": "same", "needs": ["linux-2", "linux-3"],
  "builds": { "mac-arm64": { "digest": "sha256:7777777777777777777777777777777777777777777777777777777777777777", "size": 100375224, "unpacked": 646196927 } },
  "before": [
    { "version": "3", "from": "https://example.org/mac-linux-v3/linux-arm64.tar.xz", "data": "same", "needs": ["linux-2"],
      "builds": { "mac-arm64": { "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "size": 98205460, "unpacked": 634662591 } } }
  ] }
```

A tool on a home's list. Its address is in the tool's own file, and `computers` says
who has it:

```json
{ "version": "0.180.0",
  "builds": { "linux-x64": { "digest": "sha256:8888888888888888888888888888888888888888888888888888888888888888", "size": 90000000 } },
  "before": [ { "version": "0.179.0", "builds": { "linux-x64": { "digest": "sha256:9999999999999999999999999999999999999999999999999999999999999999", "size": 89000000 } } } ],
  "computers": { "home": "install" } }
```

## As it travels

One file, `tested-1.signed`: the signatures, an empty line, and the list as it is.

```
<64 bytes in hex>
<the same by a second key, while one key takes over from another>

{"format":1,"made":…
```

A signature (ed25519) is over the words `daedalus tested list v1`, a zero byte, and every byte
after the empty line. One of a key the reader knows is enough; it looks at the first
four.

| What a computer finds | What it does | What it says |
|---|---|---|
| A later list, signed | Keeps it, and uses it. | The day it is from. |
| The one it has | Nothing. | The day it is from. |
| No signature | Throws it away. | That the newest list is not signed. |
| A signature of another key, or a list changed or cut short after it was signed | Throws it away. | That it is damaged or was not signed by Daedalus. |
| A list older than the one it was given last | Throws it away. | That it was given an older list. |
| `made` more than a day ahead of its own clock | Throws it away. | That the day has not come yet by this computer's clock. |
| Another `format` | Throws it away. | That the newest list is for a newer Daedalus. |
| A list it cannot read | Throws it away. | That it cannot read it. |
| `until` has passed | Uses what it has. Nothing stops. | That there is no news since that day. |
| Its own copy on the disk is damaged | Uses the one it was built with. | The day that one is from. |
| This Daedalus carries no key of the list | Does not ask for one. | The day its own is from, and that newer ones come with a new Daedalus. |

## The key of the list

The list has a key of its own, never a release's: who holds it chooses the image of
every app on the list, and the Linux of every Mac. It is used by hand, on a computer of
the person who holds it, and is in no service. **There is none yet.**

**Make it**, on a computer with the network off:

1. `openssl genpkey -algorithm ed25519 -aes256 -out list-key.pem`. It asks for a
   password twice, and later at each signing.
2. `openssl pkey -in list-key.pem -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n'`
   prints the public half: 64 digits.
3. Keep `list-key.pem` in two places that are not the same computer, and the password
   in a third. Then turn the network on.

**Tell Daedalus.** The 64 digits go in `LIST_PUBLIC_KEYS` in
`agent/src/node/tested.rs`, and a release of Daedalus brings them. A Daedalus from
before that release goes on with the list it was built with.

**Sign a list.** The first time, the release that holds it is made; it is never the
latest one:

```
nix/tested/sign.sh nix/tested/list.json tested-1.signed list-key.pem
gh release create tested --latest=false --title "Tested versions" --notes "Every Daedalus looks here once a day."
gh release upload tested tested-1.signed --clobber
```

**Change it for another.** Make the new one, add its public half beside the old one, and
release. From then on sign with both: `sign.sh LIST OUT old.pem new.pem`. Once no
Daedalus from before that release is in use, sign with the new one alone and take the old
half out in the next release.

**It leaked, or is lost.** Release a Daedalus with a new half in place of the old one. A
list signed with the old key is then not used any more, and each computer goes back to the
one it was built with. Until a computer has that release, a leaked key still counts there.
