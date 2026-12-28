#!/usr/bin/env bash
# One case of e2e-packages.sh, in a container that is thrown away after it.
# shellcheck disable=SC2015,SC2329 # `no` ends it; the cases are called by their names
set -euo pipefail

case="$1"
set --
curl() { no "it went to the network by itself"; }
# install.sh, all but its last lines, which begin it.
# shellcheck disable=SC1091,SC2034 # made by e2e-packages.sh; install.sh reads them
. /w/install.sh
# shellcheck disable=SC2034 # install.sh reads them
system=here arch=x86_64 tmp=/var/tmp/daedalus.test
mkdir -p "$tmp"

no() { echo "NO: $*"; exit 1; }
is() { [ "$(dpkg-query -W -f='${db:Status-Status}' "$1" 2>/dev/null)" = "$2" ]; }
there() { for p in "$@"; do is "$p" installed || no "$p is not there"; done; }
off() { for p in "$@"; do ! is "$p" installed || no "$p is still there"; done; }
halves() { dpkg-query -W -f='${Package} ${db:Status-Status}\n' | grep -v ' installed$' || true; }

# What install_linux does with them.
add() {
  rm -f "$tmp/$NEEDS.deb"
  (set -eu; plan_packages; [ ! -e "$tmp/$NEEDS.deb" ] || add_packages) 2>&1
}
# The words before, and the deed.
take_off() { GONE=1 /w/agent for_real --ignored --nocapture 2>&1; }
# Everything dpkg and apt hold, and every setting.
all() {
  dpkg-query -W -f='${Package}:${Architecture} ${db:Status-Status}\n'
  apt-mark showmanual | sed 's/^/asked for /'
  find /etc -type f -exec md5sum {} +
  ls -A /var/lib /opt
}
# made NAME DEPENDS [RECOMMENDS]: a package of the person's own.
made() {
  mkdir -p "/tmp/$1/DEBIAN"
  printf 'Package: %s\nVersion: 1\nArchitecture: all\nMaintainer: x\nDescription: x\nDepends: %s\nRecommends: %s\n' \
    "$1" "$2" "${3:-dpkg}" >"/tmp/$1/DEBIAN/control"
  dpkg-deb -b "/tmp/$1" "/tmp/$1.deb" >/dev/null
}
# hold SECONDS: another program at work on the packages, as unattended-upgrades.
hold() {
  perl -e 'use Fcntl; for my $f ("/var/lib/dpkg/lock-frontend", "/var/lib/dpkg/lock") {
    open(my $h, "+>", $f); push @h, $h;
    fcntl($h, F_SETLK, pack("s s l! l! i", F_WRLCK, 0, 0, 0, 0) . ("\0" x 16)) or die "no: $!" }
    sleep $ARGV[0]' "$1" &
  sleep 0.5
}
# their WORDS: apt as the person runs it.
their() {
  DEBIAN_FRONTEND=noninteractive apt-get -qq -y -o Dir::State::lists="$tmp/lists" \
    -o Dir::Cache::archives="$tmp/archives" "$@" >/tmp/their 2>&1 </dev/null || { cat /tmp/their; no "apt-get $*"; }
}
# stop EXE…: dead at once, as with the power.
stop() {
  for p in /proc/[0-9]*; do
    case " $* " in *" $(readlink "$p/exe" 2>/dev/null || echo -) "*) kill -9 "${p#/proc/}" || true ;; esac
  done
  sleep 1
}
# said WORDS: they are in what it said (/tmp/said).
said() { grep -qE "$1" /tmp/said || no "it does not say: $1"; }

case_fetch() {
  mkdir -p "$tmp/lists" "$tmp/archives"
  apt update
  # shellcheck disable=SC2046 # words
  apt -y --download-only install $(needs | tr -d ,) jq >/dev/null
  cp -r "$tmp/lists" "$tmp/archives" /kept/
}

case_clean() {
  all >/tmp/before
  add
  there podman passt unzip "$NEEDS"
  [ "$(apt-mark showmanual | grep -E '^(podman|passt|daedalus-agent-needs)$')" = "$NEEDS" ] || no "apt thinks they were asked for"
  [ -z "$(ls "$DATA")" ] || no "something of it is left"
  echo "── again"
  [ -z "$(add)" ] || no "the second time it did something"
  take_off | tee /tmp/said
  said '^PLAN Some\(\("[^"]* podman '
  said '^GONE Ok'
  rmdir "$DATA"
  all >/tmp/after
  diff /tmp/before /tmp/after || true
  # On so bare a system apt leaves what another package recommends.
  for p in podman uidmap passt aardvark-dns catatonit unzip libvulkan1 libgomp1; do off "$p"; done
  [ -z "$(halves)" ] || no "settings are left: $(halves)"
  [ ! -e /etc/containers ] || no "/etc/containers is left"
}

case_theirs() {
  their install unzip jq
  their remove jq # leaves libjq1, which nothing needs
  made theirs-old libgomp1
  their install /tmp/theirs-old.deb
  apt-mark auto theirs-old >/dev/null
  add
  echo "── asked for since, by the person and by a package of theirs"
  their install passt
  made theirs-new catatonit uidmap
  their install /tmp/theirs-new.deb
  take_off | tee /tmp/said
  said '^GONE Ok'
  for p in unzip passt theirs-old libgomp1 libjq1 theirs-new catatonit uidmap; do
    there "$p"
    ! grep -qE "^PLAN .*[\" ]${p}[\" ]" /tmp/said || no "it says $p goes"
  done
  off podman aardvark-dns "$NEEDS"
}

case_settings() {
  mkdir -p /etc/containers
  echo '# mine' >/etc/containers/registries.conf
  add
  [ "$(cat /etc/containers/registries.conf)" = '# mine' ] || no "their settings are changed"
  echo ' ' >>/etc/containers/policy.json
  policy="$(md5sum /etc/containers/policy.json)"
  take_off | tee /tmp/said
  for f in registries.conf policy.json; do
    said "^PLAN .*/etc/containers/$f, which was changed"
    said "^GONE Err\(Theirs\(.*/etc/containers/$f, which was changed"
  done
  [ "$(cat /etc/containers/registries.conf)" = '# mine' ] || no "their settings are gone"
  [ "$(md5sum /etc/containers/policy.json)" = "$policy" ] || no "their settings are gone"
  off podman
}

case_broken() {
  made theirs-broken not-to-be-found
  ! dpkg -i /tmp/theirs-broken.deb >/dev/null 2>&1 || no "it is not broken"
  all >/tmp/before
  ! add >/tmp/said || no "it went on"
  cat /tmp/said
  said 'cannot add programs now; the reason is above.*Nothing was changed on this computer'
  all >/tmp/after
  diff /tmp/before /tmp/after || no "something was changed"
  dpkg -r theirs-broken >/dev/null
  add
  there podman
  echo "── broken since: said, and not repaired"
  dpkg -i /tmp/theirs-broken.deb >/dev/null 2>&1 || true
  take_off | tee /tmp/said
  said '^GONE Err\(Failed\("apt-get says: .*[Uu]nmet'
  is theirs-broken unpacked || no "it was repaired"
  there podman "$NEEDS"
  dpkg -r theirs-broken >/dev/null
  take_off | tee /tmp/said
  said '^GONE Ok'
  off podman
}

case_bits32() {
  dpkg --add-architecture i386
  apt update
  their install libgomp1:i386 libdrm-amdgpu1:i386
  add
  there podman libgomp1:amd64 libgomp1:i386
  [ -z "$(add)" ] || no "the second time it did something"
  take_off | tee /tmp/said
  said '^GONE Ok'
  there libgomp1:i386 libdrm-amdgpu1:i386
  off podman libgomp1:amd64
}

case_offline() {
  all >/tmp/before
  ! add >/tmp/said || no "it went on"
  cat /tmp/said
  said 'Is this computer online\? Nothing was added'
  said '[Rr]esol|[Cc]onnect'
  all >/tmp/after
  diff /tmp/before /tmp/after || no "something was changed"
}

case_busy() {
  hold 6
  add
  there podman
  hold 6
  take_off | tee /tmp/said
  said '^GONE Ok'
  off podman
}

case_cut() {
  add >/dev/null &
  until [ -n "$(halves)" ]; do sleep 0.05; done
  # The power takes the script too, before it can put anything right.
  kill -9 $!
  stop /usr/bin/apt-get /usr/bin/dpkg /usr/bin/dpkg-deb
  [ -e "$CUT" ] && [ -n "$(halves)" ] || no "it was not cut"
  add | tee /tmp/said
  said 'finishing what an earlier install left'
  there podman "$NEEDS"
  [ -z "$(dpkg --audit)" ] && [ ! -e "$CUT" ] || no "it is not whole"
  echo "── and as it goes"
  take_off >/dev/null &
  while is podman installed; do sleep 0.02; done
  stop /w/agent /usr/bin/apt-get /usr/bin/dpkg
  take_off | tee /tmp/said
  said '^GONE Ok'
  off podman passt aardvark-dns "$NEEDS"
  [ -z "$(halves)" ] || no "something is half there: $(halves)"
}

case_used() {
  add
  mkdir -p /var/lib/containers/storage/overlay-images
  echo '[]' >/var/lib/containers/storage/overlay-images/images.json
  take_off | tee /tmp/said
  said '^PLAN .*podman, because root uses it'
  said '^GONE Err\(Theirs\("podman, because root'
  off unzip "$NEEDS"
  their autoremove
  there podman aardvark-dns
  [ -e /var/lib/containers/storage/overlay-images/images.json ] || no "what root kept is gone"
}

case "$case" in fetch | offline) ;; *) cp -r /kept/. "$tmp" ;; esac
"case_$case"
echo DONE
