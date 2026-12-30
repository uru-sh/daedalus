# LiteLLM, the gateway

One address and one key per caller for every model and every MCP server. What the host must
bring is in the header of `litellm.nix`.

## Traps

- **Never change or drop `LITELLM_SALT_KEY`.** It encrypts every secret LiteLLM keeps in its
  database. Without it those rows cannot be read again. The master key can change: edit
  `env.sops`, rebuild, restart.
- **A thinking model spends `max_tokens` on thinking first.** With a small number the answer is
  a 200 with empty content. Send `chat_template_kwargs: {"enable_thinking": false}`, or give
  several times the length you expect, and treat empty content as an error.
- **Never put a sign-in page in front of `/v1`.** Its callers send a key and cannot follow one.
- `docker.litellm.ai` is on some block lists. The image comes from `ghcr.io/berriai/litellm`.
- LiteLLM reads its env files only when it starts. After a key or a token changes, restart
  `podman-litellm`, and also each consumer: it keeps the old value in memory.
- To change a virtual key, delete its line in the state file and rebuild. For Daedalus' own MCP
  token, delete the file, then restart `daedalus-mcp-token` and `podman-litellm`.
- If the sign-in is broken: `https://<host>/fallback/login`, user `breakglass`, password
  `UI_BREAKGLASS_PASSWORD`. To change it, also restart `litellm-breakglass-sync`.
- It cannot carry 3D models: it has no such mode, and a pass-through address answers 403 to
  every virtual key (letting one through is a paid feature). A caller dials that model server
  itself.

## Decided

- **Nobody gets the master key by default.** It makes keys, reads what everybody asked and
  changes the gateway. Each caller has its own key.
- **Callers name a role** (`smart`, `embeddings`), never a model. Another model then takes one
  change and touches no app. `embeddings` is the exception: another model there means every
  stored vector is made again.
- **A key reaches no MCP server until it is granted.** If its holder runs what a model writes,
  narrow it with `mcpToolPermissions` too. A list kept by the client is only a suggestion.
- **Each MCP server is published on its own** (`exposeRemotely`, or its name in `fleet.services.remoteConnectors`). `/mcp/`, all of them together,
  is never published: a new server would be on the internet the day it is declared.
- Making the key values and telling the gateway about them are two units. A consumer needs only
  the first, so it never waits for the gateway.
- Web search is the gateway's (SearXNG, no address of its own).

## Waiting

- Send 3D models through the gateway too. Waits for: https://github.com/BerriAI/litellm/pull/57089 in a release. Since: 2026-12-28.
