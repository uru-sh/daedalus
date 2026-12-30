---
paths:
  - "**/*.md"
---

# Where knowledge goes

One fact, one place: the folder it is about. This holds for this repository and
for a home's private configuration repository.

## Which file

Take the first line that fits.

| What you know | Where it goes |
|---|---|
| Why this line of code is as it is | A comment on that line |
| How to do something, step by step | A skill |
| True of one app or area, for every home | `AGENTS.md` in its folder here |
| True of one app or area, only in this home (a decision, an address, a person, a habit) | `custom/<id>/AGENTS.md` in the home's repository. For an app that is only the home's: its own folder there |
| True of an app we write, in its own repository | `AGENTS.md` there |
| True for one kind of file, in every folder | A path rule in `.claude/rules/` |
| A hard rule, or a decision that is true everywhere | The root `AGENTS.md`, under 200 lines |
| Something a person needs to install, use or repair it | `README.md` or `docs/` |
| How the operator wants to work, or a fact of no repository | Memory |

This repository is public. If a sentence names a home, its people, its addresses,
its hours or its habits, it goes to the home's repository.

A few lines go into the parent folder's file. A folder with nothing to say has no
file. The name is always `AGENTS.md`, never with a `CLAUDE.md` beside it: that one
hides it.

## The folder file

These headings, in this order, each only if it has something:

- **What it is.** Two lines under the title.
- **Traps.** What looks right and is wrong, and how to tell.
- **Decided.** The choice and its reason. If something would change it, say what.
- **Hacks.** What it is, why it is there, what would replace it.
- **Waiting.** One line per item, in exactly this form:

```
- <What we will do>. Waits for: <one of the five below>. Since: <YYYY-MM-DD>.
```

| Waits for | It is time when |
|---|---|
| `https://github.com/<owner>/<repo>/pull/<n>` or `…/issues/<n>` | it is merged or closed |
| `https://github.com/<owner>/<repo>/pull/<n> in a release` | a release holds it |
| `https://github.com/<owner>/<repo>/releases from v<version>` | that version or a later one is out |
| `<YYYY-MM-DD>` | the day comes |
| `the operator` | they answer a question that was put to them |

Prefer the pull request to the issue: an issue closes before the fix is out. A
beta or release candidate is not a release. For anything else (another site, a
version in nixpkgs, an advisory) give the date to look again, and the link on the
line below. Work that nobody has built waits for no answer: it is a card, or a row
of the list of things held.

`./dev check knowledge` holds the form, and a home asks twice a week whether a wait is over.

More detail goes on indented lines below. Something with no such signal ("when it
gets slow") is not waiting: it is a decision, with what would change it.

## What must go

Something of ours that is there for a time (a trial, an old form still accepted, a switch that is
off until something is done) has a row in `temporary.json` at the root of the repository, with a
day:

```
{ "what": "…", "where": "<file or folder>", "why": "…", "until": "<YYYY-MM-DD>" }
```

Work that hangs on somebody else's release is under Waiting instead; a thing is never in both. A
comment that begins with `Temporary:` or says `TEMPORARY` is refused in a file the list does not
name, and so is a row whose file is gone: `./dev check knowledge`.

When a day has come, of a row or under Waiting, `./dev check temporary` fails. Only that, once a
week on GitHub, and a home mails it to its operator. It never stops a push, a landing or a restart:
a fix for a security hole must not wait for somebody's tidying. Take the thing out with its row, or
move the day and say why.

## Write a line without being asked

In the same commit as the work, when you:

- lost time to something the code does not show: a trap;
- chose between two ways, or the operator did: a decision, with the reason;
- worked around a fault that is not ours: a hack, and a waiting line with its link;
- found a line that is no longer true: correct it, or delete it.

Read the file first. Change the line that is there; do not add a second.

## Never written

- What the code, the lock file or git already says: versions, lists of files, counts.
- What was done, when, by whom, in which commit. "Done" deletes the line.
- The same fact in a second place. Link to the first.
- A secret's value.
- A guess. Say what you measured, or that you did not.
