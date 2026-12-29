# Proton Bridge

Proton's own program that offers the mailbox over IMAP and SMTP. It needs a paid plan.

## Traps

- **Nothing goes in front of its ports, ever.** They listen on 127.0.0.1 in a network of their
  own, and the one client joins that network. Proton never hardened them against a program beside
  them: a login as `crash@bandicoot` stops Bridge before any password, SMTP takes a login without
  TLS, and the one password reads, sends and deletes for good. The community images that put a
  forwarder in front are wrong for this.
- **A changed or lost `BRIDGE_VAULT_KEY` empties the vault.** The account then needs a new sign-in,
  and the client gets a new password and certificate.
- **Without a keychain Bridge does not stop**: it locks the vault with an empty key, so the vault is
  as good as plain text. And when the keychain is there but the item is not, it makes a new key and
  wipes the vault. So the entrypoint builds the keychain at each start and reads the key back
  before Bridge runs.
- **Bridge logs the key of its vault** at the `info` level, at every start. Keep `--log-level warn`.
- **Its token is a shell.** Whoever holds the token of its gRPC interface can run code as Bridge. It
  stays in the supervisor.
- **Do not lag behind.** Proton ends old versions from its side, with no date announced: every call
  is refused with code 5003, "please update".
- **A delete or a move arrives later.** Bridge answers at once and applies it after, so a count
  can be wrong for some seconds.
- **"Connection refused" may mean that Proton is down.** Bridge closes its ports while it cannot
  reach Proton, and opens them when it can.
- **Its IMAP can hang while all else looks alive**: it takes connections and never answers the login.
  `proton-bridge-imap-watch` restarts it, and mails after three restarts that did not help.
- **One Bridge for each state folder.** `proton-bridge-cli` stops the service first for that reason.
- **Its folder is in no backup, on purpose**: the index holds subjects and addresses in clear. A new
  sign-in and a sync build it again: `sudo proton-bridge-cli`, on a terminal of the server.
- The status file holds subjects and senders, so only the operator may read it. Never put more in it.

## Decided

- Built from source with nixpkgs' recipe, not Proton's package. That leaves out the launcher, which
  would run updates it downloads, and the crash reports. Proton supports only its own packages, so a
  fault in ours is ours.
- No updates by itself, no telemetry, and TLS on both ports, set again at every start.
- The client may send nothing but replies, because it holds the password.
- The control plane reads one file. Nothing outside the container can ask Bridge anything.

## Hacks

- `imap-watch` is a restart in place of a repair. Proton has not named the cause of the hang.

## Waiting

- Read the release notes for a repair of the hang, and take `imap-watch` out if there is one. Waits for: 2027-03-31. Since: 2026-12-28.
  No issue of Bridge for it was found.
