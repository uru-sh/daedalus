#!/usr/bin/env bash
# The Mac's app as a release packages it (package.sh), signed ad hoc, and what a Mac says and
# runs of it: the bundle, the zip, the disk image. Run by ./dev check desktop-package.
set -euo pipefail
cd "$(dirname "$0")/.."
pkg="$(mktemp -d)"
mnt=""
clean() {
  [ -z "$mnt" ] || hdiutil detach "$mnt" >/dev/null || true
  rm -rf "$pkg"
}
trap clean EXIT

cargo build --locked -p daedalus-agent --features controller
cargo build --locked -p daedalus-app
version="$(grep -m1 '^version = ' Cargo.toml | sed 's/version = "\(.*\)"/\1/')"
BRIDGE=1 macos/package.sh "$version" "${CARGO_TARGET_DIR:-target}/debug" "$pkg"

app="$pkg/Daedalus Agent.app"
codesign --verify --deep --strict --verbose=2 "$app"
# Read whole first: `grep -q` leaving early would SIGPIPE codesign
# under pipefail.
said="$(codesign -dv "$app/Contents/MacOS/daedalus-agent" 2>&1)"
grep -qx 'Identifier=me.toscanini.daedalus-agent' <<< "$said"
said="$(codesign -dv "$app" 2>&1)"
grep -qx 'Identifier=me.toscanini.daedalus-agent-tray' <<< "$said"
linux="$app/Contents/MacOS/daedalus-agent-linux"
said="$(codesign -dv --entitlements - --xml "$linux" 2>&1)"
grep -qx 'Identifier=me.toscanini.daedalus-agent-linux' <<< "$said"
grep -q com.apple.security.virtualization <<< "$said"
"$linux" state "$(mktemp -d)/none" | grep -q '"running":false'
"$app/Contents/MacOS/daedalus-agent" version
# The same programs under the new names, inside: whole on their own too.
new="$app/Contents/Helpers/Uru.app"
codesign --verify --deep --strict --verbose=2 "$new"
for pair in sh.uru.window: sh.uru.service:/Contents/MacOS/uru sh.uru.service-linux:/Contents/MacOS/uru-linux; do
  said="$(codesign -dv "$new${pair#*:}" 2>&1)"
  grep -qx "Identifier=${pair%%:*}" <<< "$said"
done
# Until the switch is on (names/src/called.rs) it says the old name, whatever its file is.
grep -Eq '^(uru|daedalus-agent) ' <<< "$("$new/Contents/MacOS/uru" version)"
# The menu and the window built in the window server, then gone.
DAEDALUS_AGENT_SMOKE=1 "$app/Contents/MacOS/daedalus-agent-tray"
# The zip unpacks to the one bundle, as the updater requires.
x="$(mktemp -d)"
ditto -x -k "$pkg/daedalus-agent-universal-apple-darwin.app.zip" "$x"
[ "$(ls "$x")" = "Daedalus Agent.app" ]
# The disk image: the app, the Applications link, the window's art
# and the stored layout (dmg-layout.DS_Store).
mnt="$(mktemp -d)"
hdiutil attach -readonly -nobrowse -mountpoint "$mnt" "$pkg/daedalus-agent-macos.dmg" > /dev/null
test -d "$mnt/Daedalus Agent.app"
[ "$(readlink "$mnt/Applications")" = /Applications ]
test -f "$mnt/.background/background.png"
test -f "$mnt/.DS_Store"

# The other look packages too, whichever is on (look/native.xcconfig): its icon in every size, and the
# image that wears it. These programs again, so only what is around them is new.
hdiutil detach "$mnt" > /dev/null
mnt=""
other="$pkg/other"
mkdir "$other"
LOOK=NEW macos/package.sh "$version" "${CARGO_TARGET_DIR:-target}/debug" "$other"
iconutil -c iconset "$other/Daedalus Agent.app/Contents/Resources/AppIcon.icns" -o "$other/icon.iconset"
[ "$(find "$other/icon.iconset" -name '*.png' | wc -l | tr -d ' ')" = 10 ]
mnt="$(mktemp -d)"
hdiutil attach -readonly -nobrowse -mountpoint "$mnt" "$other/daedalus-agent-macos.dmg" > /dev/null
cmp "$mnt/.VolumeIcon.icns" "$other/Daedalus Agent.app/Contents/Resources/AppIcon.icns"
said="$(xattr -px com.apple.FinderInfo "$mnt" | tr -d ' \n')"
[ "${said:16:4}" = 0400 ]
