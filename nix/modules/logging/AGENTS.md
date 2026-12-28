# Logging

Loki keeps the logs and Alloy collects them: the system journal, where every container writes, and
the few files named in `fleet.logFiles`.

## Traps

- **Ask Loki once and wait.** It answers few questions at a time; asking again only makes the
  queue longer.
- Loki has no address of its own. Read it through Grafana.
- A container nobody named in `fleet.logStacks` gets its own name as `stack`. One started by hand
  without a name goes under `adhoc`.
- Nothing is edited here to drop a line or to add a file: the app that knows it writes
  `fleet.logDrops` or `fleet.logFiles`.
- The rules that set labels work on the journal only. A file's labels go in its own entry.

## Decided

- Alloy runs in a container like everything else. The price is the group it borrows to read the
  journal (`keep-groups`).
