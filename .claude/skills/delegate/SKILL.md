---
name: delegate
description: Give a part of the work on this repository to another agent, or do such a part. Use when work is split over several clones that one person joins at the end.
---

**Who gives the work** writes: what must be true at the end, which files belong to
others at the moment, which checks and proofs it needs, and where the result goes. Not
the solution, unless it is decided. A clone for each: `git clone <this> <folder>`.

**Who does it:**

- Work in your clone and your result folder alone. Commit there. Never push, never
  touch another clone or a running server.
- Build what was asked, whole. If you think it should be otherwise, build it and say
  so; do not quietly do less.
- `.claude/rules/` for what you touch. Prefer deleting to adding. No fallback for a
  form that nobody uses. Plain words, short comments. No shell inside a `.nix` file.
- Code that one system alone uses is behind its `cfg`, or the others fail on it.
- Small commits; each one builds.
- Never print a secret or an environment. If something stops you on purpose, a hook or
  a permission, stop that path and report it. Do not go around it.
- At most two heavy jobs at once: others share the computer. Ask nobody; a question
  nobody answers is written in the report.
- At the end: `./dev check all`, the proofs that were asked for (`--here`), then
  `./dev patch <result folder>`, which leaves the patch and what the checks said.
- Remove the build output you made.

**The report**, short: what is done (commits), what was run and what it said, what
differs from the request, what to watch when it goes live, what is left. What you did
not run, say that you did not.

**Who joins the work** applies `work.patch` on its base, reads it, and runs `./dev check
all` on the whole: parts that are right alone can be wrong together.
