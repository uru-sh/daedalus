# The small Linux on a Mac

What it is and how it is made: `README.md`. What was measured: `NOTES.md`.

## Traps

- **What is not on the data disk is gone at the next start.** The system disk is a fresh copy of the
  image each time. Only what is mounted from `data.img` lasts, and where that is mounted must be the
  folder the agent in the image keeps the apps in (`BASE`). In `mac-linux-v3` it was not. Nothing
  failed, and all that apps kept was lost at each restart.
- **One start shows nothing of it.** `restarts.sh keeps IMAGE` starts an image again and again. Both
  workflows run it: before an image is published, and before an agent that names one is.
- **An agent is released after its Linux.** How the two talk is a number (`PROTOCOL`, `calls.rs`). With
  an image of another number on its list, an agent runs no apps.

## Decided

- **Only a disk made here and now is formatted** (`src/os/linux/apps_disk.rs`): the kernel line says so,
  and the disk is empty. `x-systemd.makefs` formats whatever it does not know, and a disk whose first
  block is lost looks new to it. Such a disk is not mounted, no app starts, and the page says so.
