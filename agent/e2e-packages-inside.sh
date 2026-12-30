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
whole() { [ -z "$(halves)" ] || no "half there: $(halves)"; }

# What install_linux does with them.
add() {
  rm -f "$tmp/$NEEDS.deb"
  (set -eu; plan_packages; [ ! -e "$tmp/$NEEDS.deb" ] || add_packages) 2>&1
}
# The words before, and the deed, all in /tmp/said. The plan goes at the end
# of a removal in which nothing failed (remove/list.rs).
take_off() {
  GONE=1 /w/agent for_real --ignored --nocapture >/tmp/said 2>&1
  cat /tmp/said
  grep -q '^GONE Err(Failed' /tmp/said || rm -f "$TAKING"
}
# Everything dpkg and apt hold, and every setting.
all() {
  dpkg-query -W -f='${Package}:${Architecture} ${db:Status-Status}\n'
  apt-mark showmanual | sed 's/^/asked for /'
  find /etc -type f -exec md5sum {} +
  ls -A /var/lib /opt
}
# made NAME DEPENDS: a package of the person's own.
made() {
  mkdir -p "/tmp/$1/DEBIAN"
  printf 'Package: %s\nVersion: 1\nArchitecture: all\nMaintainer: x\nDescription: x\nDepends: %s\n' "$1" "$2" >"/tmp/$1/DEBIAN/control"
  dpkg-deb -b "/tmp/$1" "/tmp/$1.deb" >/dev/null
}
# hold SECONDS: another program at work on the packages, as unattended-upgrades.
hold() {
  perl -e 'use Fcntl; my $all = pack("s s x4 q q i x4", F_WRLCK, 0, 0, 0, 0); my @held;
    for my $f ("/var/lib/dpkg/lock-frontend", "/var/lib/dpkg/lock") {
      open(my $h, "+>", $f) or die; push @held, $h; fcntl($h, F_SETLK, $all) or die "no: $!" }
    sleep $ARGV[0]' "$1" &
  holder=$!
  sleep 0.5
  held || no "nobody holds the lock"
}
held() { kill -0 "$holder" 2>/dev/null; }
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
# script WHICH WORDS: unzip's own script does this as it goes; `well` ends that.
script() {
  theirs="/var/lib/dpkg/info/unzip.$1"
  [ ! -e "$theirs" ] || cp -p "$theirs" /tmp/theirs
  printf '#!/bin/sh\n%s\n' "$2" >"$theirs"
  chmod 755 "$theirs"
}
well() { if [ -e /tmp/theirs ]; then mv /tmp/theirs "$theirs"; else rm -f "$theirs"; fi; }
# cut WHICH: the power goes as unzip goes, before or after its files do.
cut() {
  rm -f /tmp/now
  script "$1" 'touch /tmp/now; exec sleep 1000'
  take_off >/dev/null &
  for _ in $(seq 600); do [ ! -e /tmp/now ] || break; sleep 0.1; done
  [ -e /tmp/now ] || no "it did not come to unzip"
  kill -9 $!
  stop /w/agent /usr/bin/dpkg "$(readlink -f /usr/bin/sleep)"
  well
  [ -e "$TAKING" ] || no "it did not write down what it takes"
}
# said WORDS: they are in what it said (/tmp/said).
said() { grep -qE "$1" /tmp/said || no "it does not say: $1"; }
# goes NAME: the words before say that it goes.
goes() { grep -qE "^PLAN Some\(\(\"([^\"]* )?$1[ \"]" /tmp/said; }

case_fetch() {
  mkdir -p "$tmp/lists" "$tmp/archives"
  apt update
  # shellcheck disable=SC2046 # words
  apt -y --download-only install $(needs | tr -d ,) "$ZRAM" jq >/dev/null
  cp -r "$tmp/lists" "$tmp/archives" /kept/
}

case_clean() {
  all >/tmp/before
  add
  there podman passt unzip "$NEEDS"
  [ "$(apt-mark showmanual | grep -E '^(podman|passt|daedalus-agent-needs)$')" = "$NEEDS" ] || no "apt thinks they were asked for"
  # What podman only recommends, and it a lot more.
  off buildah criu
  [ -z "$(ls "$DATA")" ] || no "something of it is left"
  echo "── again"
  [ -z "$(add)" ] || no "the second time it did something"
  take_off
  goes podman || no "it does not say that podman goes"
  said '^GONE Ok'
  rmdir "$DATA"
  all >/tmp/after
  diff /tmp/before /tmp/after || true
  # On so bare a system apt leaves what another package recommends.
  off podman uidmap passt aardvark-dns catatonit unzip libvulkan1 libgomp1
  whole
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
  made theirs-new "catatonit, uidmap"
  their install /tmp/theirs-new.deb
  take_off
  said '^GONE Ok'
  for p in unzip passt theirs-old libgomp1 libjq1 theirs-new catatonit uidmap; do
    there "$p"
    ! goes "$p" || no "it says $p goes"
  done
  off podman aardvark-dns "$NEEDS"
}

case_settings() {
  echo 'APT::Get::Purge "true";' >/etc/apt/apt.conf.d/99theirs
  mkdir -p /etc/containers
  echo '# mine' >/etc/containers/registries.conf
  add
  [ "$(cat /etc/containers/registries.conf)" = '# mine' ] || no "their settings are changed"
  echo ' ' >>/etc/containers/policy.json
  policy="$(md5sum /etc/containers/policy.json)"
  mkdir -p /run/containers/0
  echo '{}' >/run/containers/0/auth.json
  take_off
  for f in registries.conf policy.json; do
    said "^PLAN .*/etc/containers/$f, which was changed"
    said "^GONE Err\(Theirs\(.*/etc/containers/$f, which was changed"
  done
  [ "$(cat /etc/containers/registries.conf)" = '# mine' ] || no "their settings are gone"
  [ "$(md5sum /etc/containers/policy.json)" = "$policy" ] || no "their settings are gone"
  [ -e /run/containers/0/auth.json ] || no "what root signed in to is gone"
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
  take_off
  said '^GONE Err\(Failed\("apt-get says: .*[Uu]nmet'
  is theirs-broken unpacked || no "it was repaired"
  there podman "$NEEDS"
  dpkg -r theirs-broken >/dev/null
  take_off
  said '^GONE Ok'
  off podman
}

# One that does not go: the rest does, it is said, and the next time ends it.
case_fails() {
  add
  script prerm 'echo "no, says unzip"; exit 1'
  take_off
  said '^GONE Err\(Failed\("dpkg: error processing package unzip'
  there unzip
  well
  take_off
  said '^GONE Ok'
  off podman passt unzip "$NEEDS"
  whole
}

case_bits32() {
  dpkg --add-architecture i386
  apt update
  their install libgomp1:i386 libdrm-amdgpu1:i386
  add
  there podman libgomp1:amd64 libgomp1:i386
  [ -z "$(add)" ] || no "the second time it did something"
  take_off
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

# What the list before an install says: what gets newer, and what is missing.
case_words() {
  v="$(dpkg-query -W -f='${Version}' libgcc-s1)"
  sed -i "s/$v/$v~old/g" /var/lib/dpkg/status
  (set -eu; ID="$(of_system ID)"; export ID; plan_packages; say_what) 2>&1 | tee /tmp/said
  said '^ +and a newer version of what these need'
  said '^ .* libgcc-s1 '
  printf 'Package: passt\nPin: release *\nPin-Priority: -1\n' >/etc/apt/preferences.d/theirs
  ! add >/tmp/said || no "it went on"
  cat /tmp/said
  said 'passt'
}

case_busy() {
  their install jq
  hold 6
  add
  ! held || no "it did not wait"
  there podman
  hold 8
  take_off &
  until grep -q '^PLAN' /tmp/said 2>/dev/null; do sleep 0.1; done
  echo "── since the words, and before the deed: one is nobody's, one is asked for"
  held || no "too late"
  apt-mark auto jq
  apt-mark manual unzip
  wait $!
  ! held || no "it did not wait"
  said '^GONE Ok'
  off podman
  there jq unzip
}

case_cut() {
  add >/dev/null &
  until [ -n "$(halves)" ]; do sleep 0.05; done
  # The power takes the script too, before it can put anything right.
  kill -9 $!
  stop /usr/bin/apt-get /usr/bin/dpkg /usr/bin/dpkg-deb
  [ -e "$CUT" ] && [ -n "$(halves)" ] || no "it was not cut"
  echo "── taken off before that is put right"
  take_off
  said '^PLAN Some'
  # All of it, and the next one starts afresh; or it says why not: never that nothing came.
  if grep -q '^GONE Ok' /tmp/said; then
    whole
    add >/dev/null
  else
    said '^GONE Err\(Failed.*install Daedalus again'
    add | tee /tmp/said
    said 'finishing what Daedalus left half done'
  fi
  there podman "$NEEDS"
  [ -z "$(dpkg --audit)" ] && [ ! -e "$CUT" ] || no "it is not whole"
  for when in prerm postrm; do
    echo "── as it goes, at unzip's $when"
    cut $when
    take_off
    said '^GONE Ok'
    off podman passt aardvark-dns unzip "$NEEDS"
    whole
    add >/dev/null
  done
}

# Between a removal that was cut and the next.
case_since() {
  for when in prerm postrm; do
    add >/dev/null
    cut $when
    echo "── the person asks for some of it, after unzip's $when"
    # apt asks for this first.
    dpkg --configure -a >/dev/null 2>&1 || true
    their --fix-broken install unzip passt
    take_off
    said '^GONE Ok'
    there passt
    # The one whose files were gone apt does not bring back, whoever asks.
    [ $when = postrm ] || there unzip
    off podman aardvark-dns "$NEEDS"
    their --purge autoremove unzip passt
    add >/dev/null
    cut $when
    echo "── it is installed again, after unzip's $when"
    add | tee /tmp/said
    said 'finishing what Daedalus left half done'
    there podman unzip passt "$NEEDS"
    rm "$TAKING" # as `install` does
    take_off
    said '^GONE Ok'
    off podman passt unzip "$NEEDS"
    whole
  done
}

case_used() {
  add
  mkdir -p /var/lib/containers/storage/overlay-images
  echo '[]' >/var/lib/containers/storage/overlay-images/images.json
  take_off
  said '^PLAN .*podman, because root uses it'
  ! goes podman || no "it says podman goes"
  said '^GONE Err\(Theirs\("podman, because root'
  off unzip "$NEEDS"
  their autoremove
  there podman aardvark-dns
  [ -e /var/lib/containers/storage/overlay-images/images.json ] || no "what root kept is gone"
}

# Compressed memory comes only where nothing swaps, stays at a second run, and
# goes. Whether it runs is for a whole computer: here systemd does not.
case_swap() {
  add
  off "$ZRAM"
  for theirs in "one that runs" "one for the next start" "a zram of their own" "one at /run" "Kubernetes" "no zram in this Linux"; do
    ! (
      swaps=1 units="" modules=0
      case "$theirs" in
        "one that runs") swaps=2 ;;
        "one for"*) units="swapfile.swap generated" ;;
        "a zram"*) echo >/etc/systemd/zram-generator.conf ;;
        "one at"*) echo >/run/systemd/zram-generator.conf ;;
        Kub*) kubelet() { :; } ;;
        *) modules=1 ;;
      esac
      wc() { echo "$swaps"; }
      systemctl() { echo "$units"; }
      modinfo() { return "$modules"; }
      no_swap
    ) || no "it compresses beside: $theirs"
    rm -f /etc/systemd/zram-generator.conf /run/systemd/zram-generator.conf
  done
  wc() { echo 1; }
  systemctl() { :; }
  modinfo() { :; }
  (set -eu; ID="$(of_system ID)"; export ID; plan_packages; say_what) 2>&1 | tee /tmp/said
  said "^This computer has no swap, so"
  add
  there "$ZRAM"
  unset -f wc systemctl modinfo
  [ -z "$(add)" ] || no "the second time it did something"
  take_off
  said "^GONE Ok"
  goes "$ZRAM" || no "it does not say that it goes"
  off "$ZRAM" podman
  [ ! -e /etc/systemd/zram-generator.conf ] || no "its settings are left"
  whole
}

case "$case" in fetch | offline) ;; *) cp -r /kept/. "$tmp" ;; esac
"case_$case"
echo DONE
