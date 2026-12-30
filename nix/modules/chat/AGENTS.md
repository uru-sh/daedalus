# Chat

Open WebUI, for a home without a server: it asks the models of the home's own
computers. A server has the module `open-webui` for it, which asks LiteLLM.

## Decided

- `OFFLINE_MODE` and the rest that is off: it would ask the internet for things nobody sees, and
  spend the model on titles and tags.
- `ENABLE_PERSISTENT_CONFIG` is off: what `app.json` says is what it does, also after an update.
- Its version is moved by hand, with the `first-minutes` tests: no server runs it.
