#!/usr/bin/env bash
# What an app reaches: on a computer with the agent, whose runner (the test
# node::containers::tests::networks) is given a real podman without root, and
# with the scripts of NixOS (nix/tests/own-networks/scripts.sh). The
# podman has a store, a state and a network of its own under one folder, so
# nothing that runs on this computer is seen or touched.
#
# Needs podman, ip (iproute2), nix, jq, curl and the network. Prints E2E_OK.
#
# Usage: agent/e2e-networks.sh
#   E2E_BIN      the agent's tests, already built (cargo test --no-run)
#   E2E_STORE    a store of images to read from instead of downloading
#   E2E_OUTSIDE  what an app with the internet reaches (1.1.1.1:443)
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
export E2E_IMAGE="${E2E_IMAGE:-docker.io/library/python:3-slim@sha256:f184ac0582d6fbb935f7398493e0e2dc0a378afb0ee0ce9fe9cf42529e419f76}"
export E2E_TRAEFIK="${E2E_TRAEFIK:-docker.io/library/traefik@sha256:1b619d8d1a5b81c0669c88bb131d09e8fbf578f5105e6d4bc516121ef7db0a09}"
export E2E_OUTSIDE="${E2E_OUTSIDE:-1.1.1.1:443}"

bin="${E2E_BIN:-}"
if [ -z "$bin" ]; then
  bin="$(cd "$root/agent" && cargo test --locked --no-run --message-format=json -p daedalus-agent --lib |
    jq -r 'select(.executable != null and .profile.test) | .executable' | tail -1)"
fi

work="$(mktemp -d /tmp/e2e-networks.XXXXXX)"
cat >"$work/podman" <<P
#!/usr/bin/env bash
exec podman --root $work/root --runroot $work/run --tmpdir $work/tmp \
  --network-config-dir $work/net --events-backend=file --cgroup-manager=cgroupfs \
  ${E2E_STORE:+--storage-opt additionalimagestore=$E2E_STORE} "\$@"
P
chmod +x "$work/podman"
export E2E_PODMAN="$work/podman"
# The folder is this run's own (mktemp above), and its files are podman's.
trap '"$work/podman" rm -fa -t0 >/dev/null 2>&1 || :; podman unshare rm -rf "$work"' EXIT

for image in "$E2E_IMAGE" "$E2E_TRAEFIK"; do
  "$E2E_PODMAN" image exists "$image" || "$E2E_PODMAN" pull -q "$image"
done
# A name that matches nothing would pass.
"$bin" --ignored --exact --nocapture node::containers::tests::networks::a_closed_app_is_alone_on_a_real_podman |
  tee "$work/said"
grep -q "^test result: ok. 1 passed" "$work/said"
"$root/nix/tests/own-networks/scripts.sh"
echo E2E_OK
