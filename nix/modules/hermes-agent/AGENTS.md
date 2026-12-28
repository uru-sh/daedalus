# Hermes Agent

An assistant in a chat, with a shell, web access and the MCP tools the host gives it. It reads
text other people wrote, so assume it can be talked into anything it is able to do.

## Traps

- **Whoever signs in to the dashboard can run code in the container** and read its secrets.
  Hermes checks no group: the groups its client allows at the identity provider are the only
  control.
- **Its secrets are not hidden from its own shell.** Hermes removes secrets from child
  processes by name, and does not know the names used here. The firewall is what limits a leak,
  and it lets the internet through. Give it nothing that would hurt outside: never the control
  plane's token, a podman socket, or a folder other than its own.
- **Approvals and denied commands only slow it down.** A model can phrase around both.
- **What it writes in `/opt/data` stays**: settings, skills, memories. A setting the managed file
  names cannot be changed there; any other can, at the next restart.
- **Never paste a token in the dashboard**, and never use `hermes config set` for one. It goes to
  `/opt/data/.env`, which is read after the container's environment, so it hides the real one and
  a rotation seems to do nothing. To look, print the names alone: `cut -d= -f1 /opt/data/.env`.
- **An `env.sops` that git does not track builds a gateway with no chat platform**, and no error.
- **An unknown setting is ignored in silence.** After an update, compare every key of the managed
  file with the new image's source. A list in it replaces the default list, it does not add to it.
- **Never set `HERMES_MANAGED`**: everything saved while it runs is dropped. **Never set
  `HERMES_GATEWAY_NO_SUPERVISE`**: at the next start two gateways fight.
- **Never run** `hermes update`, `setup`, `model`, `auth`, `secrets`, `debug share`, `skills
  install`, `plugins install`, `gateway start|stop|restart`, `doctor --fix`, or `sessions
  prune|optimize`. Restart only with `systemctl restart podman-hermes-agent`: that also loads the
  firewall.
- **The unit is green with the gateway dead.** The journal has only the dashboard, and
  `/api/health` answers for the dashboard alone. The gateway writes to files under
  `/opt/data/logs`, which go to Loki as `job=hermes-agent-*`; `/api/status` says `gateway_running`.
- **After three refusals (401) it drops an MCP server until it restarts.** So the start waits until
  the gateway accepts its key.
- **The speech address comes from `STT_OPENAI_BASE_URL` alone.** In the settings file it is
  dropped, and the key would go to OpenAI.
- **Hermes refuses a model window under 64000**, so the setting holds the served window, larger than
  what the gateway announces, and the compression threshold keeps prompts small enough. If the
  chat model changes, look at both numbers.
- **The "auto" settings look at the model's name** (`qwen`, `gpt`). The name here is an alias, so
  each is written out.
- **`web_extract` is offered to the model and always fails**: the search engine only searches. It
  reads pages with `curl`.
- **Never copy or restore `state.db` alone**: its `-wal` and `-shm` files belong to it.
- The first start of a new image rewrites `/opt/data/config.yaml` and leaves a copy beside it. After
  it, check the boot log, `/api/status`, `hermes tools --summary`, one read, one write that must
  ask, and one withheld tool that must be refused.

## Decided

- The firewall is loaded from outside, just after the start. That is a race, so a failed load
  removes the container, and a check loads it again every minute. The container has no right to
  change it.
- Its bridge holds the agent, the model gateway and the search engine, and nothing else. A bridge
  by itself protects nothing: all of them share one namespace that forwards between them. The
  gateway has a second address on another shared bridge, so every address here uses the name
  `litellm-fenced`.
- DNS goes to a public server, so the agent neither sees the home's names nor uses up the home's
  DNS limit.
- No sign-in in front of its own: it would break the desktop app and add nothing.
- The limit on tools is in the gateway, on the agent's key. A tool the host does not name is hidden
  and refused, also to the agent's shell. The lists are made by hand, because the gateway cannot
  tell a read from a write.
- No schedules, no plugins, no hooks, no installs while it runs. Changes to skills and memory ask
  in the chat.

## Hacks

- Each MCP server that can write is listed twice, once for reads without a question and once for
  writes with one. Hermes cannot tell them apart on this image: it looks for `readOnlyHint`
  under a name its library does not use.
- `HERMES_SKIP_CONFIG_MIGRATION=1` (in `module.json`): the migration at each start writes a file
  that is not valid YAML when the managed file names a whole section, then restores the old one.
  It also skips migrations that matter.

## Waiting

- Take out `HERMES_SKIP_CONFIG_MIGRATION` and the double MCP entries, and read the boot log. Waits for: 2027-03-31. Since: 2026-12-28.
  No issue of Hermes for either was found, and none is open from here. Do it at the first newer
  image, if that is before.
