# Shotter

The way to look at a web page from this server: `shot`. Do not start another browser container.

## Traps

- **Read `events.json` before the pictures.** A page can look perfect over a missing stylesheet or a
  broken deploy.
- **A picture of a page behind the sign-in is a picture of the sign-in.** For the control plane use
  `shot daedalus`.
- **`shot daedalus` only reads.** It has no network, only the controller's socket, and a token that
  allows GET. A flow that changes something cannot be tested with it.
- **A check is wired by its file.** `<app>.mjs` in the host's folder makes `shot-check-<app>`, and git
  must track it. A name that is no app fails the build.
- **Playwright's npm version must be the image's**, or it refuses the browser. It is read from the
  image's tag.
- By hand, a check needs the address: without one it tries a local server.
  `shot run <driver> -- -- <url>`.

## Decided

- No container that stays up. A browser open for weeks leaks memory, and each run wants a clean one.
- It uses the host's network. Elsewhere the LAN address means the container itself, and a preview
  published on 127.0.0.1 cannot be reached. The runs are our own tools.
- Checks watch and mail. They never hold or undo a deploy.
- The picture after a deploy is published also when the page failed: that is the useful one.
