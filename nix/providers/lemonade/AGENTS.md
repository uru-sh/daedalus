# Lemonade, the model server on a computer

The official app, installed and driven by that computer's agent. The code is
`agent/src/node/providers/lemonade.rs`; the gateway in front is `nix/modules/litellm`. Ask the
server and [its live documents](https://lemonade-server.ai/docs/api/lemonade/) for fields,
models and file names: they change.

## Traps

- **On Windows it serves only while somebody is signed in**: it lives in the tray. After Quit it
  stays off until the next sign-in, or a Start from Daedalus.
- **There is no password.** Whoever is on the network can use every call under `/api/v1`.
- It refuses a write from a browser whose `Origin` it does not know. The agent writes
  `allowed_origins`; do not edit that by hand.
- **One model of each kind is loaded at a time.** Another of the same kind puts the first one
  out. After a restart nothing is loaded. A saved `pinned: true` works again from the first
  request for that model.
- **A load that fails can put every model out**, pinned ones too.
- **Install one ROCm backend at a time.** All of them share one runtime of about 2 GB and the
  lock is per backend, so two installs write the same file and both fail. If the runtime is
  missing, the first load fetches it and the caller gives up waiting: `POST /install
  {"recipe", "backend": "rocm", "stream": true, "subscribe": false}`, watch `GET /downloads`,
  then `POST /downloads/control {"id", "action": "remove"}`.
- **A full card stays slow.** On Vulkan, Windows moves part of a big model to main memory when
  another one needs the card, and does not bring it back. `POST /unload` it; the next request
  loads it at full speed. ROCm cannot do this at all: the image server dies in the middle.
- whisper.cpp was about a hundred times slower on ROCm than on Vulkan. Time it before you change.
- A failed image load says why only at `log_level: debug`, in the lines tagged `Process`.
- Live transcription is a WebSocket on its own port (`websocket_port`). The published
  `lemonade-<computer>` address does not carry it.
- An image model of several files is added with `POST /pull`, `recipe: "sd-cpp"` and
  `checkpoints: {main, text_encoder, vae}`. A file behind a licence page fails as a wrong hash.

## Decided

- **The full official app on every system**, never the small build made to go inside another
  program. The agent installs it, checks its fingerprint and goes back if it does not answer.
- Backends, versions and starting it go through Daedalus or the server's own calls, not the
  installer by hand.
- Loading, unloading and options are the server's own. The gateway only sends requests.

## Hacks

- A download can fail at the last rename on Windows (`used by another process`), when a backend
  starts while it runs. A model goes on where it stopped; a backend starts from zero. Unload
  everything and do not use the models until the download ends.

## Waiting

- Remove the hack about downloads. Waits for: https://github.com/lemonade-sdk/lemonade/pull/4442 in a release. Since: 2026-12-28.
- Remove the trap about a load that fails. Waits for: https://github.com/lemonade-sdk/lemonade/pull/4543 in a release. Since: 2026-12-28.
