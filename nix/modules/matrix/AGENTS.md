# Matrix

A private Matrix server that only carries bridges (WhatsApp, LinkedIn) for one reader, an
assistant's MCP servers. No federation, nothing published.

## Traps

- **Any message that starts with `!wa` or `!li`, in any room, is an order to a bridge**
  (`logout`, `delete-chat`). Nothing that sends may ever send such a text.
- **Everything is in clear.** The server's database holds every message, WhatsApp's the
  keys of the linked device, LinkedIn's a signed-in session. A copy of one of them is the
  account. Never read them by hand, and never enter the containers: the state is on the
  page Communications › Matrix and in `/run/matrix-dashboard/status.json`.
- **`debug` writes every message to the log**, and from there to Loki. Keep `info`.
- **`status_endpoint` and `message_send_checkpoint_endpoint` stay empty.** They send the
  bridge's token to whatever address they hold.
- **`server_name` can never change.** It is in the name of every person and room.
- **A changed `OPERATOR_PASSWORD` locks `matrix-status` out** of an account that exists.
  The bridges' tokens can be made again: delete the line, restart the stack.
- **Two readers with one account need two device names**, or each ends the other's token.
- **Media that a phone must convert cannot be sent**: the image has no ffmpeg, so a GIF, a video or a
  voice note for WhatsApp fails.
- WhatsApp drops a linked device when the phone stays offline about 14 days. LinkedIn ends
  sessions when it likes. Both show on the page; the remedy is linking again, on a terminal
  of the server: `matrix-whatsapp-link qr` (or `phone +<number>`), `matrix-linkedin-link
  password` (or `cookies`). What is typed goes only to the bridge.

## Decided

- They listen on 127.0.0.1 in a network of their own, with a firewall that lets only the
  bridges out to the internet. Being on a podman bridge protects nothing.
- An empty container owns that network, so that updating a program never drops it.
- No encryption between the bridge and the server. Both are on this machine, the bridge
  has the text anyway, and the reader would need the keys.
- The bridges are built from source with `goolm`, not taken as the official image: that
  one is not signed, and libolm has known faults.
- One MCP server for each network, never one for both.
- The releases are moved by hand, after reading what changed. For Synapse, check the
  signature with `cosign` first (the command is in the header of `matrix.nix`): the
  server accepts any image.
- The operator's own account is no admin. A second registration covers that one name alone, so what
  the phone sends arrives as the operator, and no token can act as anybody else.

## Waiting

- Take LinkedIn's bridge from nixpkgs and delete `mautrix-linkedin.nix`. Waits for: 2027-01-31. Since: 2026-12-28.
  Its recipe is in nixpkgs' 26.11 branch (https://github.com/NixOS/nixpkgs/pull/604426). It must be
  in the nixpkgs a home locks, still built with `goolm`.
