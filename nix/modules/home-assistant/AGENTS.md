# Home Assistant

The home-automation hub, in the host's network so that it can find devices.

## Traps

- **Two errors at every start are expected.** `aiodhcpwatcher: Cannot watch for dhcp packets`: the
  sniffer needs a right that rootless podman cannot give; devices are still found, from the ARP table
  and the names the DNS server gives, a little later. `habluetooth` asks for NET_ADMIN and NET_RAW:
  giving them changes nothing, because the kernel wants them outside the user namespace. Only the
  repair of a stuck adapter is lost. Ignore that notice in the UI.
- **The trusted proxies must name the host's own address too**, not only the bridge's range: that is
  where a connection from traefik comes from here. Without the range as well, every request
  through the tunnel seems to come from traefik.
- **`ip_ban` stays off.** Wrong tokens and passwords come from those two addresses whoever sent them,
  so a ban shuts everybody out, on the LAN and through the tunnel.
- **Any key under `homeassistant:` makes Settings › General read-only.** That is the file, not a fault.
- **Never leave `automatic_user_linking` on.** With it, an account at the identity provider takes over
  any user of the same name, and skips the second factor. A link made once stays without it.
- **psycopg2 comes with the image by accident**: no manifest of the recorder names it. Look after every
  update: `podman run --rm --entrypoint python3 <image> -c "import psycopg2"`.
- **The model for Assist is set in the UI**, as a part of the LiteLLM entry, and lives in `.storage`. A
  model that thinks first needs `enable_thinking` set to false in `chat_template_kwargs`, or it
  answers late or empty.
- **An Ember mug serves one device.** While a phone holds it, connecting ends in a bare `TimeoutError`,
  though the mug still says it is free: turn off the phone's Bluetooth. The first connection then
  fails with `Unlikely Error`: put the mug in pairing mode and keep `sleep 150 | sudo bluetoothctl`
  open. Commands sent into it do not work; the open session does. Again after each reset.

## Decided

- The host's network, not a bridge: discovery is multicast on the LAN.
- The configuration is a file here, mounted read-only. Automations, scripts and scenes stay the UI's.
- Components are pinned trees, not HACS, and their packages are in the image, so nothing is installed
  while it runs. The price: the image is built before the container starts.
- Its own login stays. The first start needs a local owner with a password, and it is the way in
  when the identity provider is down. `auth_providers: []` would remove it, but breaks the sign-in
  page on recent versions (https://github.com/christiaangoossens/hass-oidc-auth/discussions/67).
- It does not wait for the identity provider at start. The house must work without it.
- The recorder keeps ten days, the default. The long statistics stay for years anyway.

## Hacks

- `local_openai` stands in for the built-in OpenAI integration, which has no field for another
  address. If that gets one, the component and `demoji` in the image can go.

## Waiting

- Look for an address field in the built-in OpenAI integration. Waits for: 2027-03-31. Since: 2026-12-28.
