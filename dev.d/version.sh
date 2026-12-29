# shellcheck shell=bash
# Where the version of a release is written: here and nowhere else in ./dev. A release has a build
# number, which agents compare, and a name, which people read.

version_now() { sed -n 's/^version = "\(.*\)"/\1/p' agent/Cargo.toml | head -n 1; }

name_now() { jq -r .release agent/names/names.json; }

version_write() { # version name
  local f three
  for f in agent/Cargo.toml agent/app/Cargo.toml; do
    swap "$f" "1,/^version = /s/^version = .*/version = \"$1\"/"
  done
  swap agent/names/names.json "s/\"release\": \"[^\"]*\"/\"release\": \"$2\"/"
  # Apple wants three numbers.
  three="$(jq -rn --arg n "$2" '$n | split(".") + ["0", "0"] | .[:3] | join(".")')"
  swap ios/Config/Shared.xcconfig "s/^MARKETING_VERSION = .*/MARKETING_VERSION = $three/"
  # The lock files and the pages' constants follow from these.
  DEV_FIX=1 bash dev.d/check.sh locks
  DEV_FIX=1 bash dev.d/check.sh agent-generated
}

# shellcheck disable=SC2154 # $build is of lib.sh
swap() { # file, sed's words: `sed -i` is another command on a Mac
  sed "$2" "$1" >"$build/swap" && cat "$build/swap" >"$1"
}
