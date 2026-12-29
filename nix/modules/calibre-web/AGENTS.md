# Calibre-Web

What the app is and how it signs people in are in [README.md](README.md).

## Traps

- **It and its MCP server move together.** The server (`calibre-web-mcp`) from 0.4 speaks the JSON API of
  Calibre-Web-Automated 5 and nothing older; 0.3 spoke the pages that 5 took away.
- **A start takes in everything that waits in the ingest folder.** Look there before an update.
- It needs memory: 600 MB at rest and 1.1 GB after an import. Version 4 needed 30 MB.
- By itself it asks once a day for a new version (which also counts the install) and once a week for
  the next books of a series. It downloads no book by itself.

## Waiting
- Use `/health` as `healthPath`. Waits for: 2027-02-01. Since: 2026-12-28.
  It answers without a sign-in, so `healthKey` and its variable go.
