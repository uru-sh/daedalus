# T3 Code

One place that runs coding agents on this server and shows them in a browser, the desktop app
or a phone.

## Traps

- **A paired device is a shell as the operator, `sudo` included.** T3 Code is no sandbox and says so.
  All the care here is about who gets a session, none about what a session can do.
- **A rebuild does not restart it**, because every running agent and terminal is its child. A new
  build or policy waits for `sudo systemctl restart t3code`, which ends every running turn.
- **Never `t3 up`, `t3 update`, `t3 service install` or the maker's installer.** Each puts a second
  copy under `~/.t3`. The version comes from the list of tools.
- **An unknown key in the policy stops the server.** Run `t3 policy check` on the file first.
- **The sign-in page is not the only door.** Every container of this server and an SSH port forward
  reach the port directly. What stops them is the pairing, so keep the port closed in the firewall
  and never write a pairing token to a log.
- **The phone and desktop apps cannot pass the sign-in page.** They come in by T3 Connect, through a
  tunnel of T3's own, beside the sign-in and not behind it. What keeps a stolen account out is
  `requireConnectDeviceApproval`: leave it on.
- Linking T3 Connect also sends the titles of threads and projects to T3's relay, for the phone's
  notifications. Settings › Sharing & access turns that off.
- **Never add a project with the server stopped**, and look before you add one: `t3 project add` adds
  the same folder twice.
- **A newer command than the running server refuses its database.** After an update, restart first.
- The command writes its log to stdout. A script that reads its answer sets `T3CODE_LOG_LEVEL=Error`.
- Nothing limits where its browser goes: the internet, the LAN, every service on loopback.
- A project hidden on the page stays in T3 while it holds a thread. Nothing else is ever removed.

## Decided

- It listens on every address, with the port closed in the firewall. Traefik's connection comes to
  the LAN address and T3 Connect's to loopback, and one setting must serve both.
- The agents and their versions belong to the list of tools, so the policy names each agent's program
  and turns off every update by itself.
- A highest mode is always named in the policy, also when it is the highest there is: only then do
  the start arguments and the environment of the agents come from the policy alone.
- It runs without systemd's protections. Its children push, build and run `sudo nixos-rebuild`.

## Hacks

- Its browser is one exact build of Chrome that it downloads by itself, and a downloaded program does
  not start on NixOS. The same browser comes from the store, and each start links it under the
  version T3 asks for. The build fails if T3 names its version in another way. A setting for the
  browser's path would replace this.

## Waiting

- Look for a setting for the browser's path, and drop the link in `serve.sh`. Waits for: 2027-03-31. Since: 2026-12-28.
  No issue of T3 Code for it was found.
