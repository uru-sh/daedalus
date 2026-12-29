# Registry

zot, the home's own image registry. The builder pushes each app's image here and the server
pulls it, without a password, to run it.

## Traps

- **The images are only here.** After a total loss each app needs one build from its repository.
- **Never delete a repository's folder by hand.** Images share layers, and a shared one may lie
  in the folder you delete. Name it in `retireRepositories`; take the name out when it is empty.
- **zot dies if it cannot read its sign-in settings at start**, and then no app can deploy. It is
  in `fleet.sso.discoveryConsumers` for that reason.
- **Never send images through the tunnel.** Cloudflare refuses a body over 100 MB.
- `docker pull` without a login is refused on purpose; `podman pull` works.
- `meta.db` holds the push times that the cleaning reads. It goes with the images: never remove it
  alone.
- The rendered configuration is in `/run/registry`, not `/run/zot`. systemd empties a folder with
  the container's name when the container stops.

## Decided

What is kept. The rules are in `assets/config.json`, which cannot hold a comment:

- **The order counts.** zot takes the first policy that matches a repository, so `cache/**` stays
  above `**`. Inside a policy, one rule that keeps a tag is enough: a long `pushedWithin` for every
  tag would cancel the shorter rules above it.
- `latest` and `buildkit` are kept by name, never by age. zot once lost its push times and
  everything looked old at the same moment
  ([#4233](https://github.com/project-zot/zot/issues/4233)).
- Build cache: 48 hours. Each build leaves a tag for each step, and most of the disk goes there. An
  app that is worked on fills its cache again every day.
- Apps: the last ten `sha-` images. Further back, build from the repository.
- Any other tag: 72 hours. `candidate-` images are read within minutes, and an image pushed by hand
  stays long enough to be seen.
- A manifest without a tag is kept for a day: it may be a push that is not finished.

The rest:

- Reading is open to all at home. The builder writes and cannot delete. The operator's own account
  can do both.
- The read and write limits are 600 seconds. With zot's 60, one slow layer breaks the whole push.

## Waiting

- Read the notes on the new storage format, and move the sign-in id and secret of `assets/config.json` to a `credentialsFile`, before the update. Waits for: https://github.com/project-zot/zot/releases from v2.2.0. Since: 2026-10-26.
