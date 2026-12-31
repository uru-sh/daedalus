#!/usr/bin/env bash
# The phone's app built, and DaedalusKit tested, in a simulator made for this and deleted after:
# the Mac's own simulators are somebody's. On a Mac with Xcode and rustup, with the screens in
# place (build-screens.sh; on GitHub another job hands them over). Run by ./dev check phone-app.
set -euo pipefail
cd "$(dirname "$0")/.."
major="${XCODE_VERSION:-27}"
major="${major%%.*}"
work="$(mktemp -d)"
udid=""
clean() {
  status=$?
  # The tail of a failed xcodebuild log is its command list, not the reason: the errors last.
  if [ "$status" != 0 ]; then
    grep -hE "(: error: |recorded an issue|✘|\*\* .* FAILED)" "$work"/*.log | sort -u | head -150 || true
  fi
  [ -z "$udid" ] || xcrun simctl delete "$udid"
  rm -rf "$work"
  exit "$status"
}
trap clean EXIT

xcodebuild -version | grep "^Xcode $major\." || { echo "this needs Xcode $major" >&2; exit 1; }
scripts/build-core.sh

read -r runtime device < <(xcrun simctl list runtimes -j | jq -r --arg v "$major." \
  '[.runtimes[] | select(.isAvailable and .platform == "iOS" and (.version | startswith($v)))] | last // empty
   | "\(.identifier) \([.supportedDeviceTypes[] | select(.productFamily == "iPhone")] | last | .identifier)"') || true
if [ -z "${runtime:-}" ]; then
  echo "no iOS $major simulator on this Mac: run  xcodebuild -downloadPlatform iOS  there once" >&2
  exit 1
fi
udid="$(xcrun simctl create daedalus-check "$device" "$runtime")"
echo "$device, $runtime"

xcodebuild build -project Daedalus.xcodeproj -scheme Daedalus -destination "id=$udid" \
  -derivedDataPath "$work/derived" CODE_SIGNING_ALLOWED=NO 2>&1 | tee "$work/build.log"

# A build has the resources of one look (look/native.xcconfig), and the other look builds too.
app_in() { find "$1/Build/Products" -maxdepth 2 -name "*.app" -path "*iphonesimulator*" | head -1; }
drawn() { xcrun assetutil --info "$1/Assets.car" | grep -c "\"Name\" : \"$2\"" || true; }
old="$(app_in "$work/derived")"
if grep -q "^LOOK = OLD" ../look/native.xcconfig; then
  if [ -e "$old/Geist.ttf" ] || [ "$(drawn "$old" PlaceTall)" != 0 ]; then
    echo "error: the old look carries files of the new one" | tee "$work/look.log" >&2
    exit 1
  fi
fi
xcodebuild build -project Daedalus.xcodeproj -scheme Daedalus -destination "id=$udid" LOOK=NEW \
  -derivedDataPath "$work/new" CODE_SIGNING_ALLOWED=NO 2>&1 | tee "$work/build-new.log"
new="$(app_in "$work/new")"
watch="$(find "$new/Watch" -maxdepth 1 -name "*.app" | head -1)"
if [ ! -e "$new/Geist.ttf" ] || [ "$(drawn "$new" PlaceTall)" = 0 ] || [ "$(drawn "$watch" Lit)" = 0 ]; then
  echo "error: the new look is without its files" | tee "$work/look.log" >&2
  exit 1
fi

# A package with several products gets one generated scheme for all of
# them, "<name>-Package"; it carries every test target.
rm -rf ../build/Tests.xcresult
(cd Packages/DaedalusKit && xcodebuild test -scheme DaedalusKit-Package -destination "id=$udid" \
  -derivedDataPath "$work/derived" -resultBundlePath "$OLDPWD/../build/Tests.xcresult") 2>&1 | tee "$work/test.log"
