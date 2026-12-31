# wg-easy

The WireGuard server of the home and its web page. The tunnel needs only its key: it stays
up whether or not anybody can sign in to the page.

## Traps

- **Pocket ID must mark the mail address as verified.** wg-easy answers 401 `Email is not
  verified` for a person without it. It is a tick on the user in Pocket ID.
- **The first admin and the Pocket ID account are two accounts.** Users are matched on
  the identity's `sub`, never on the mail address.
- **The first admin's password lives in two places**: the app's database and the home's
  `env.sops`. Change both together, and give that account no TOTP: the control plane signs
  in with it, by Basic auth, and that fails with TOTP.
- `/login?auto_launch=false` shows a password form, but its answer is refused at traefik.
- `INIT_*` counts on an empty database alone.
- The bridge `traefik` stays first in the list: podman numbers the interfaces in that
  order, and the tunnel goes out by `eth0`.

## Decided

- **iptables is nf_tables, never legacy.** The app's hooks call `iptables`, which the image
  links to iptables-legacy. A kernel without the legacy tables refuses with `Table does not
  exist`. A read-only `/etc/alternatives` points the names at the image's own nft programs,
  so nothing is edited in the app.
- **`OAUTH_AUTO_REGISTER` makes every new person an admin**: the app has no roles. That is
  acceptable only because its Pocket ID client lets in the `admins` group alone. Never widen
  that group.
- **Passwords are on for the control plane's calls**, the only use. wg-easy's API takes only
  Basic auth, and there is no way to make a second user.
- **traefik refuses passwords on the hostname** (`wg-easy-deny.yml`): the hostname has no
  gate before it, since the app signs people in itself. Whoever reaches port 51821 directly
  (the control plane, a member of `traefik-net`, a peer at the tunnel's address) can still
  try the password, so it is long and random.
- **The control plane has a bridge of its own**, `wg-easy-api`, internal, without a way out.
  Its controller holds no password; the broker renders its own copy.
- No `sso.discoveryConsumers`: discovery is read when somebody signs in, so an identity
  provider that is down breaks the sign-in and not the container.
- **`way-in/` answers on this app's port while the app is down**, with a copy of its keys: off until
  the host sets `wayIn.enable`. It is no part of this app's unit, so turning it on restarts nothing.
  A change there is proven by `./dev prove way-in`: a mistake in it is found by nobody until the
  house is out of reach.
