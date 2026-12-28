# Healthchecks

Watches scheduled jobs: each must ping on time, and a mail goes out when one does not. Gatus asks
"is it up?", this asks "did it run?". The jobs ping it through `platform/hc-ping`.

## Traps

- **It believes the name in `X-Forwarded-Email`**, so nothing but the proxy may reach it. It has a
  bridge of its own, and the database joins that bridge, not the app the shared one.
- Pings (`/ping`, by UUID), the API (`/api`, by key) and badges skip the gate and check the caller
  themselves. The proxy removes the header there.
- Without `SECURE_PROXY_SSL_HEADER` Django thinks the page is not HTTPS, and every form fails.
- The database keeps everything; `/data` is scratch. When the web server or one of the two mail
  senders stops, the container stops.
- Its `env.sops` in the home's vault must hold `SECRET_KEY`. Migrations run at each start.
