# The small Linux that runs apps on a Mac

Podman needs a Linux, so on a Mac the agent keeps one: hidden, small, and only
while an app needs it. A person installs nothing and is asked nothing for it.

```
the agent (root, launchd)          the Mac's side: what should run, the ports,
  node/containers/                 the secrets, the places
  os/macos/containers.rs           podman, asked over a socket
  os/macos/linux.rs                the image, the machine started and stopped
        │ commands (helper.swift's header)
daedalus-agent-linux               the machine: Apple's Virtualization library,
  helper.swift                     a job of the person's own session
        │ vsock 1024 (calls), 1026 (visits)
daedalus-agent inside              in the Linux: podman, folders, the clock
  os/linux/inside.rs
```

| file | what |
|------|------|
| `helper.swift`, `helper.sh` | the machine program; compiled and signed, with `entitlements.plist` |
| `image.sh` | makes the Linux: Debian 13 as it was on one day, podman, the agent |
| `mac-linux` in `nix/tested/list.json` | the image a Mac runs, by its fingerprint (`agent/pins/README.md`) |
| `e2e.sh`, `e2e/` | everything on a real Mac, from nothing to nothing |
| `by-hand.sh` | before and after a test by hand of the installed Daedalus: refuses where apps hold data |
| `restarts.sh` | an image started twice, on Linux: what an app kept is there; and what older ones left comes to a new one |
| `NOTES.md` | what was measured, and how |

## What holds

- **The system is replaced, the data never.** Each start is from a fresh copy of
  the image. What the apps have is on a second disk, `own/data.img`, made once.
  The disk of an older Linux that kept it elsewhere is in `own/left/` until all of it was brought over (`AGENTS.md`).
- **That disk is as large as the Mac's own, and takes only what is written to it.** One that an older
  version made smaller grows at its next start, and never gets smaller. What apps delete, the Mac has back.
- **It is checked before each mount, and a damaged one is said.** What `e2fsck -p` cannot repair is not
  mounted: no app starts, nothing is written or deleted, and the pages say what to do (`calls.rs`, `damaged`).
  It is no fault of the image's, so the one before is not tried. `mac-linux-v3` does not know it yet.
- **Apps never take the Mac's last 5 GB.** A file in their disk, `held-back`, takes the room the Mac has
  not got, so an app meets a full disk, which it knows, and not one that fails its writes. It follows
  the Mac's free room every second (`src/node/containers/ballast.rs`).
- **Written means written.** Both disks are `cached` with `full` writes: what a
  database was told is on the disk is on the disk. Never `automatic`.
- **No port on the Mac.** The agent's front reaches an app through a socket file
  of the machine program, which carries each connection over vsock. The Linux has the Mac's network to go out by, behind
  its address translation, so nothing on the home network reaches in.
- **Only folders that were picked.** Never a home whole, never its `Library`. Each has
  one of 16 places in the machine, so picking one more disturbs no running app.
- **The clock** is given on waking and every minute.
- **One image runs or the one before it does.** Another fingerprint is another
  image. One that does not come up is refused and the last one runs again.
- **Its memory follows the apps**: what they say they need (`memoryMb`) and 0.5 GB, never
  less than a quarter of the Mac (2 to 4 GB), never more than half. Apple's library gives
  a running Linux no more, so another size is another start and every app is away for it, a
  minute or more: the pages say so before the yes. Images are downloaded first.
- **Its size changes only for what somebody asked for**: it grows for a change that asks for
  more than the apps that run, and shrinks after a change that asks for less. A look never changes it, nor
  does an app that did not start. Apps that have less than they ask for run in that, and
  the page says so.
- **The size that worked is kept** (`size.json`), written only once the Linux is up with it. A
  size that does not start is given up, with the reason, for the one before, and is not tried
  again until Daedalus starts again. A Mac that does not say how much memory it has is left as
  it is. A Linux that does not stop in time says nothing of the size.
- **Before another size each app ends before its database**: its parts stop in the opposite of
  the order they start in. When the Mac shuts down, all stop together (`os/linux/inside.rs`).

## Remove

`containers off` removes all but the disk with what the apps kept, if they kept
anything. `containers remove-all --sure` (root) removes that too, with the secrets and the
places. `uninstall` does what `off` does.

## An app with two folders

`containers status` and the computer's page name the second one. To change them, in Terminal:
`sudo daedalus-agent containers other APP`. The app closes for a moment and opens with the other one; the
same again changes back. Neither is deleted.

## A new image

When Debian has security updates move `snapshot` and `SOURCE_DATE_EPOCH` in
`image.sh`; when `calls.rs`'s `PROTOCOL` changes, or the agent needs a program
that is not in it, a new image is needed as well.

1. Merge, then push a tag `mac-linux-v<n>`: `.github/workflows/mac-linux.yml`
   builds it twice, compares, and publishes a release that is not the latest.
   Before that it starts it twice: what an app wrote must still be there (`restarts.sh keeps`).
2. Commit what the run prints as `mac-linux` in `nix/tested/list.json`, its `needs` too: an agent that
   lacks one of those words leaves the image alone, so the list may go out before the agent does. What
   older agents can run stays under `before`: `mac-linux-v3` for 0.5.4 and 0.5.5. Move `made` too: of
   two lists the later counts.
3. The next list that is signed brings it, and so does the next agent. A Mac moves to
   it when Daedalus starts there next.

To try one that is not published: `image.sh` on an arm64 Debian, its `pin.json`
with a `from` as `<data>/linux-pin.json` on the Mac, `containers on`.
`e2e.sh IMAGE [IMAGE2]` does all of it in a folder of its own; `e2e.sh memory` only what the
memory does, with the published image.
