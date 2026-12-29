# What the Rust steps need on a Linux with nothing of it. The release is the one of
# agent/rust-toolchain.toml (./dev check toolchains compares them).
FROM docker.io/library/rust:1.95.0-bookworm
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends \
    libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev xvfb xauth musl-tools file jq age \
  && rm -rf /var/lib/apt/lists/*
RUN curl -fsSL -o /usr/local/bin/sops https://github.com/getsops/sops/releases/download/v3.13.3/sops-v3.13.3.linux.amd64 \
  && echo "e5bec3346a873ae91d871550f3e698c1aad962aff462a080e40f25fde17fef6b  /usr/local/bin/sops" | sha256sum -c --quiet && chmod 755 /usr/local/bin/sops
RUN rustup component add clippy rustfmt \
  && rustup target add x86_64-pc-windows-gnu x86_64-unknown-linux-musl aarch64-apple-darwin \
    aarch64-apple-ios aarch64-apple-ios-sim
# A C compiler for the other systems: the crate `ring` builds C. Pinned by its fingerprint.
RUN curl -fsSL -o /tmp/zig.tar.xz https://ziglang.org/download/0.14.1/zig-x86_64-linux-0.14.1.tar.xz \
  && echo "24aeeec8af16c381934a6cd7d95c807a8cb2cf7df9fa40d359aa884195c4716c  /tmp/zig.tar.xz" | sha256sum -c --quiet \
  && mkdir /opt/zig /opt/ios-sdk && tar -xJf /tmp/zig.tar.xz -C /opt/zig --strip-components=1 && rm /tmp/zig.tar.xz
COPY zig-cc.sh /opt/zig-cc.sh
RUN chmod 755 /opt/zig-cc.sh \
  && for t in x86_64-windows-gnu aarch64-macos aarch64-ios aarch64-ios-simulator; do ln -s /opt/zig-cc.sh /usr/local/bin/zcc-$t; done \
  && printf '#!/bin/sh\nexec /opt/zig/zig ar "$@"\n' >/usr/local/bin/zar && chmod 755 /usr/local/bin/zar
ENV CC_x86_64_pc_windows_gnu=zcc-x86_64-windows-gnu AR_x86_64_pc_windows_gnu=zar \
    CC_aarch64_apple_darwin=zcc-aarch64-macos AR_aarch64_apple_darwin=zar \
    CC_aarch64_apple_ios=zcc-aarch64-ios AR_aarch64_apple_ios=zar \
    CC_aarch64_apple_ios_sim=zcc-aarch64-ios-simulator AR_aarch64_apple_ios_sim=zar \
    SDKROOT=/opt/ios-sdk ZIG_GLOBAL_CACHE_DIR=/cache/zig CARGO_HOME=/cache/cargo CARGO_TARGET_DIR=/build
