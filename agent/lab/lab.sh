#!/usr/bin/env bash
# Builds and runs the lab in a container that holds nothing of this computer.
#   lab.sh build               the lab, against the tree's own line
#   lab.sh older <tag>         the same program with the line of an older agent, as
#                              it was released: git fetch --tags
#   lab.sh run <set>...        see src/cases.rs; `short` and `long`
# LAB_AT_ONCE: how many cases at once. LAB_BEFORE=1: both sides are the older
# one. LAB_CARGO: another cargo home. RUST_LOG goes to the processes.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
agent=$(dirname "$here")
cargo=${LAB_CARGO:-$here/.cargo}
mkdir -p "$cargo" "$here/out"
box=(podman run --rm --cpus 5 --memory 10g --pids-limit 8000
  -v "$agent":/agent -v "$cargo":/cargo -w /agent/lab
  -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/agent/lab/target
  -e LAB_AT_ONCE -e LAB_BEFORE -e LAB_OUT=/agent/lab/out -e RUST_LOG
  -e LAB_OLDER=/agent/lab/older/target/release/line-lab)
image() {
  podman image exists line-lab || podman build -q -t line-lab -f "$here/Containerfile" "$here"
}

case ${1:-} in
  build)
    image
    exec "${box[@]}" line-lab cargo build --locked --release -j 5
    ;;
  older)
    image
    of=${2:?the tag of the older agent}
    is=older
    case $of in *-v0.50.*) is=v50 ;; esac
    rm -rf "$here/older/agent"
    mkdir -p "$here/older/agent"
    git -C "$agent" archive "$of" . | tar -x -C "$here/older/agent"
    mkdir -p "$here/older/agent/lab"
    cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,src} "$here/older/agent/lab/"
    exec "${box[@]}" -e CARGO_TARGET_DIR=/agent/lab/older/target -w /agent/lab/older/agent/lab \
      line-lab cargo build --release -j 5 --features "$is"
    ;;
  run)
    shift
    # Networks in networks: no more than a user without rights may do.
    exec "${box[@]}" --network none --cap-add NET_ADMIN --cap-add SYS_ADMIN \
      --security-opt seccomp=unconfined --security-opt unmask=ALL --device /dev/net/tun \
      line-lab target/release/line-lab run "$@"
    ;;
  *)
    sed -n '2,8s/^# //p' "$0"
    exit 2
    ;;
esac
