# getbased

A personal health record (github.com/elkimek/get-based): labs, trends, genome, wearables.
Five containers: the app, its sync relay, the context gateway beside it, the Knowledge Base
with its library page, and an MCP server.

## Traps

- **The data is in the browser, not here.** The app's container holds nothing and no backup
  of the server covers it. The copies are the browser itself and the backups exported from
  Settings. Clearing the site's data loses everything since the last one.
- **The relay cannot bring the data back alone.** It stores what it cannot read. A new device
  needs the profile's sync mnemonic; without it the relay's copy is noise.
- **What sync does not carry**: the relay's address, the analytics switch, theme and time
  format, wearable and Apple Health history. Each browser sets them itself. It does carry the
  AI, voice and Knowledge Base settings with their keys, so a key is typed once.
- The app waits 60 s for the first byte of a chat, 30 s between bytes and 180 s for a PDF. A
  model that has to load first can use all of it: warm it, or try again.
- Apple Health's `export.zip` is unpacked in memory: import it on a computer, or give the bare
  `export.xml`. For 23andMe, unzip `genome_*.zip` first.
- **A new model cache does not load.** onnxruntime refuses bge-m3's weights through the
  cache's links (`External data path escapes model directory`). After a wipe or a new model:
  unset `HF_HUB_OFFLINE` for one start, then in the snapshot folder replace each link with a
  hard link to its file (`ln -f "$(readlink -f F)" F`).
- The gateway's `embeddings` and `reranking` are no use to the Knowledge Base: it cannot call
  them, and computes its own on the processor.
- `/query` searches the active library alone.
- The library page's `/api/auth/api-key` gives the Knowledge Base's key to whoever is signed
  in; the Pocket ID gate before it keeps that to the admins.

## Decided

- **Traefik is the only outsider that can dial any of them.** The relay takes any client and
  makes an owner on the first write, and one malformed line stops it. Each group has an
  isolated bridge; only the MCP server is on two of them.
- **The page may talk to four places**: itself, the gateway, the relay, the Knowledge Base
  (`CONNECT_ORIGINS`, enforced by `assets/serve.mjs`). Upstream allows any address. Cloud AI,
  models in the browser, the weather for the Light page and the wearables' clouds fail before
  a byte leaves. The same rule stops upstream's analytics script.
- **Not run**: upstream's proxy, its profile sharing and its Companion. Each is a way out for
  the data.
- **No Pocket ID gate before the relay and the Knowledge Base.** A WebSocket cannot follow the
  redirect, and the app sends no cookie to the Knowledge Base. In its place: home network and
  VPN only, the isolation, encryption end to end, signatures per owner, a key. What is left:
  anybody at home can fill the relay's 2 GB with data of their own, and then the real owner's
  writes are refused. Nothing of theirs can read the owner's data.
- `CONTEXT_CLIENT_IP_HEADER` is not set. traefik cannot overwrite the header, so a client
  could choose its own limit. Without it everybody shares one, 300 a minute.
- **The Knowledge Base never calls Hugging Face** (`HF_HUB_OFFLINE`): otherwise whoever holds
  its key could make it load any model.
- **A key that lists the MCP server reads the decrypted record.** Give it in
  `mcp.nix`, never in the key's own list. Two tools are given to nobody: one answers with the
  Knowledge Base's key, the other changes the library the app searches.
- With `exposeRemotely` on, what the MCP server answers goes to the model of whoever called.
- The app's bundle is unmodified. Its build reads git, so the source is committed once into a
  throwaway repository first.
