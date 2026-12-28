# Factorio

A game server that people play on, with a web page to manage it.

## Traps

- **The version must be the players' version**, or they cannot join.
- **A new version changes the saves for good.** The one before may not open them.
- **It needs more than ten seconds to stop**, to write the last save. Keep `--stop-timeout`.
- The server's port for commands is not published, so nothing outside can count the players. Ask
  before a restart.

## Decided

- The web page keeps OFSM's own sign-in and stays on the LAN. In front of it, the identity provider
  would ask people to sign in twice.

## Waiting

- Put the page behind the identity provider, with `FSM_AUTH_MODE=proxy`. Waits for: https://github.com/OpenFactorioServerManager/factorio-server-manager/releases from v0.11.0. Since: 2026-12-28.
  In that mode OFSM takes the user's name from a header, only from `proxy_trusted_cidrs`. Give the
  page a private bridge: a whole shared one would let every container on it choose a name.
  https://github.com/OpenFactorioServerManager/factorio-server-manager/pull/451
