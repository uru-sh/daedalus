# Seerr

Requests and discovery in front of Jellyfin, Radarr and Sonarr.

## Traps

- Its three connections are entered on its own settings page, not declared: Jellyfin
  at `http://jellyfin:8096`, Radarr and Sonarr at `host.containers.internal` on 7878
  and 8989, a name the downloads module points at the private link.
- `LOG_LEVEL` is `info` because the default logs a line for every scheduled job, each
  minute.

## Decided

- People sign in with their Jellyfin account, with no gate in front: a gate would ask
  everybody to sign in twice. Its own OpenID Connect replaces this, below.

## Hacks

- `assets/redact-stderr.cjs` is loaded before the app. When Seerr cannot reach Radarr
  or Sonarr it prints the whole failed request, about 150 lines with their API keys in
  the URL and the headers. The file makes that one line and removes anything that looks
  like a key. It goes when Seerr stops printing them.

## Waiting

- Sign in through Pocket ID: declare the client, turn OpenID Connect on in Seerr. Waits for: https://github.com/seerr-team/seerr/pull/2715 in a release. Since: 2026-07-15.
