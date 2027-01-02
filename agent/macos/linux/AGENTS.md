# The small Linux on a Mac

What it is and how it is made: `README.md`. What was measured: `NOTES.md`.

## Traps

- **What is not on the data disk is gone at the next start.** The system disk is a fresh copy of the
  image each time. Only what is mounted from `data.img` lasts, and where that is mounted must be the
  folder the agent in the image keeps the apps in (`BASE`). In `mac-linux-v3`, which 0.5.4 and 0.5.5
  run, it was not: one was renamed and the other came from a name. Nothing failed, and all that apps
  kept was lost at each restart.
- **One start shows nothing of it.** `restarts.sh keeps IMAGE` starts an image twice with a file
  written between. Both workflows run it: before an image is published, and before an agent that
  names one is. It fails on `mac-linux-v3`, as it should.
- **An older agent starts any image whose `needs` it knows**, and only brings nothing over: 0.5.4 and 0.5.5 on
  the next image would begin every app empty. So a new image says `linux-3`, which they do not know
  (`src/os/mac_linux.rs`), and beside an image that is here that word is left out, so that one put back to
  0.5.5 goes on with it and not with v3.
- **An agent released with an older Linux on its list runs no apps.** It does not start v1, v2 or v3
  (`NOT_ANY_MORE`, `src/os/brought.rs`), so the new image is on the list first.
- **The disks of an older Linux have the same label as the system's**, so its root is found by the
  disk's own name (`virtio-system`), never by `LABEL=`.

## Decided

- **What v3 left is brought over, never deleted first** (`src/os/brought.rs`, `src/os/linux/brought.rs`,
  `left()` in `helper.swift`). The disk is put aside under its date, Linux reads a clone of it, copies
  beside the apps' folders, compares all of it, and compares once more after another start. Only then
  does the disk go. No app starts before that. Several disks are brought each for itself: going back
  to 0.5.5 and forward again makes another.
- **An app that has two folders keeps both.** The one that was on the lasting disk stays in use, and
  the page names the other with its day and size. `daedalus-agent containers other APP` changes them,
  and nothing chooses by itself: which one is right only the person knows.
- **What cannot be saved:** what an app kept under 0.5.4 or 0.5.5 until the last restart of the Mac, or
  of its Linux, before the update. It was gone at that restart already.
- **This code stays** as long as a Mac with 0.5.4 or 0.5.5 can come straight to the newest version.
  Without it, such an update deletes what the apps kept.
