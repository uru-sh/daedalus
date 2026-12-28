#!/bin/bash
# A C compiler for another system, called zcc-<zig's name of it>. It drops what
# the Rust crate `cc` adds for Apple's and Microsoft's own compilers.
target="${0##*/zcc-}" out=() skip=""
for a in "$@"; do
  if [ -n "$skip" ]; then
    skip=""
    continue
  fi
  case "$a" in
    -arch | -isysroot) skip=1 ;;
    -m*-version-min=* | -mtargetos=* | --target=* | -m64) ;;
    *) out+=("$a") ;;
  esac
done
# zig has no headers of iOS; those of macOS that `ring` includes are the same.
case "$target" in aarch64-ios*) out=(-isystem /opt/zig/lib/libc/include/any-macos-any "${out[@]}") ;; esac
exec /opt/zig/zig cc -target "$target" "${out[@]}"
