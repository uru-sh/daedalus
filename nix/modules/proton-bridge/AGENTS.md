# Proton Bridge

Proton's own program that offers the mailbox over IMAP and SMTP. Why it runs as it does is
in the header of `proton-bridge.nix`.

## Traps

- **Nothing goes in front of its ports, ever.** They listen on 127.0.0.1 in a network of their
  own, and the one client joins that network. Proton never hardened them against a program
  beside them, and the one password reads, sends and deletes.
- **A delete or a move arrives later.** Bridge answers at once and applies it after, so a count
  can be wrong for some seconds.
- **Its folder is in no backup, on purpose**: it holds mail in clear. A new sign-in and a sync
  build it again: `sudo proton-bridge-cli`, on a terminal of the server.
