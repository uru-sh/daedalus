#!/bin/sh
# Install or update the daedalus agent on this Mac or Linux machine.
#
#   curl -fsSL https://daedalus.toscanini.me/install.sh | sudo sh
#
# Downloads the newest agent-v* release of the engine repository (the site
# serves this file from agent/install.sh on main, so the line never names a
# version) and registers it with the OS's service manager. From then on the
# agent keeps the machine awake, keeps one connection to the controller
# (the box's agent) — it listens on nothing the LAN can reach — runs
# Claude Code's remote control for the user who ran sudo, and updates itself.
# Run again, it brings the newest release and keeps config.toml.
# `sudo daedalus-agent uninstall` takes all of it away again: it says first
# what goes and what stays, and asks whether your data goes too.
#
#   macOS 13 or newer: Daedalus Agent.app, the same bundle the disk image
#     carries (the website's "Download for Mac"), unpacked and checked here,
#     then its own `install`, which puts it in its place under
#     /Library/Application Support/daedalus-agent (root's alone) and registers
#     the service as a root LaunchDaemon and the menu bar app as a LaunchAgent
#     in every user's session; it records the user who ran sudo
#     (installer.json), the one user santree's socket and the log-out serve
#     besides root, and refuses to change a recorded one without
#     --replace-operator. For a Mac with nobody at it (over ssh); with a
#     person at it, the disk image is the same install.
#   Linux: Ubuntu 24.04 and Debian 13 or newer, x86_64 and aarch64. Anything
#     else is refused before a thing is written (`supported`). First the
#     packages of the system that apps and models need, by an empty package of
#     our own that needs them (`plan_packages`); then the static service
#     under /opt/daedalus-agent/bin — and on x86_64 the app, for desktops —
#     then `daedalus-agent install`: a root systemd service, the session as a
#     systemd user unit for the user who ran sudo (lingering on, so Claude
#     remote control runs with nobody logged in), and the app started at
#     every graphical login. The newest release that carries a build for this
#     architecture is the one installed. Run again, it finishes what was cut
#     and changes nothing else. README.md, "What it puts on a Linux", is the
#     whole list.
#
# Trust at install: every file is checked against the release's signed
# manifest (release.json) by SHA-256, and the manifest against the release
# key: always on Linux, on a Mac where its openssl can check ed25519 (else
# HTTPS to GitHub is the trust). Every later update is verified by the
# agent itself against the release key it carries.
#
# Environment: DAEDALUS_REPO (owner/name), DAEDALUS_AGENT_VERSION (e.g. 0.5.0
# instead of the newest).
#
# Pairing — which controller key to trust. The machine trusts none
# it was not told of: installed without --pin it runs unpaired and connects to
# nothing. At the end, with a terminal to ask on (/dev/tty, even under
# `curl | sh`), the script asks for the key from Computers › Add and manage and
# runs `daedalus-agent pair`; Enter, or no terminal, skips it and prints the
# command for later (the app's "This computer" does it too). Never
# waits without a terminal. A paired machine waits for approval: six digits
# are printed here and shown in Computers › Add and manage, where an owner checks
# they are the same and approves. Nothing older than 0.41.0 is installed on a
# Mac: older ones do not pair. Computers › Add and manage also gives a line that pairs
# at once, written to config.toml (also on a reinstall):
#
#   curl -fsSL https://daedalus.toscanini.me/install.sh | sudo sh -s -- \
#     --pin 3f2a:9c01:… --controller box.lan:7788
#
# Without --controller the agent asks DNS for the controller's SRV record.
set -eu
# Root's umask under `sudo sh` can be 077, which would leave the agent's
# directories unreadable to the user the menu bar app, the tray and the
# session run as.
umask 022

REPO="${DAEDALUS_REPO:-uru-sh/daedalus}"
VERSION="${DAEDALUS_AGENT_VERSION:-}"

# --at HOST:PORT and --key FINGERPRINT, passed on to `install` as they are said
# (an agent older than 0.48 knows only --controller and --pin); on a
# Mac, --replace-operator.
LINK_ARGS=""
REPLACE_OPERATOR=""
while [ $# -gt 0 ]; do
  case "$1" in
    --at | --key | --controller | --pin)
      [ $# -ge 2 ] || { echo "install.sh: $1 needs a value" >&2; exit 1; }
      case "$2" in *[!A-Za-z0-9.:_\[\]-]*) echo "install.sh: $1 $2: unexpected characters" >&2; exit 1 ;; esac
      LINK_ARGS="$LINK_ARGS $1 $2"
      shift 2
      ;;
    --replace-operator)
      REPLACE_OPERATOR="--replace-operator"
      shift
      ;;
    *) echo "install.sh: unknown argument $1 (known: --at HOST:PORT, --key FINGERPRINT, --replace-operator)" >&2; exit 1 ;;
  esac
done
die() { echo "install.sh: $*" >&2; exit 1; }

# offer_pairing AGENT: on an unpaired machine, ask for the controller key on
# the terminal when there is one and pair with it; otherwise, or on Enter,
# say how to pair later. `pair --check` exits 0 when the machine is paired.
offer_pairing() {
  "$1" pair --check >/dev/null 2>&1 && return 0
  echo
  key=""
  # Opening /dev/tty fails without a controlling terminal: no question then.
  # (In a subshell: a failed redirection on a special builtin ends dash.)
  if (true </dev/tty) 2>/dev/null; then
    printf 'Paste the home key from Computers › Add and manage (Enter to skip): ' >/dev/tty
    IFS= read -r key </dev/tty || key=""
    key="$(printf '%s' "$key" | tr -d ' \t\r')"
  fi
  case "$key" in
    "") ;;
    *[!A-Fa-f0-9:-]*) echo "install.sh: that is not a home key" >&2 ;;
    *) "$1" pair --pin "$key" && return 0 ;;
  esac
  echo "pair it with the home key from Computers › Add and manage:"
  echo "  sudo daedalus-agent pair --pin <key>"
  echo "or in the daedalus app, where there is one"
}

command -v curl >/dev/null || die "curl is needed"

api="https://api.github.com/repos/$REPO/releases?per_page=30"

# The oldest release this script installs: the first whose machines trust
# only a controller key they were given (a pin, or `pair` as root), never
# the first that answers, and whose tray pairs only through an elevated
# `pair` — and on a Mac the first that pairs at all (set below). Nothing
# older is installed, by name or as the newest.
MIN_VERSION="0.21.0"

# at_least V: V is MIN_VERSION or newer, by the three numbers.
at_least() {
  [ "$(printf '%s\n%s\n' "$MIN_VERSION" "$1" | sort -t. -k1,1n -k2,2n -k3,3n | head -n 1)" = "$MIN_VERSION" ]
}

# Every agent-v* release's version from MIN_VERSION on, newest first. GitHub
# lists newest-first, but the sort is by the three numbers so a patch to an
# older line never wins.
agent_versions() {
  curl -fsSL -H 'Accept: application/vnd.github+json' -H 'User-Agent: daedalus-agent-install' "$api" |
    grep -o '"tag_name": *"agent-v[0-9][0-9.]*"' | sed 's/.*"agent-v\([0-9.]*\)"/\1/' |
    sort -t. -k1,1nr -k2,2nr -k3,3nr |
    while IFS= read -r v; do if at_least "$v"; then echo "$v"; fi; done
}

# Whether a release asset exists (GitHub answers a download with a redirect).
has_asset() {
  curl -fsIL -o /dev/null "https://github.com/$REPO/releases/download/$1/$2"
}

# The release's signed manifest (agent/src/update/feed.rs): release.json
# names every asset's SHA-256, and its signature is checked against the
# release key the agent carries (agent/src/update/mod.rs, the first of
# RELEASE_PUBLIC_KEYS) where this machine's openssl can check ed25519 —
# OpenSSL 3 can, macOS's LibreSSL cannot, and there the hashes alone are
# checked and trust is HTTPS to GitHub, as it always was at install.
RELEASE_KEY="27dc531d10284f3de682907886cbef2f1c380b7cd8fecd91f93691ce6f1aa62f"

# hex2bin HEX: the bytes, with nothing but printf (no xxd on a minimal system).
hex2bin() {
  for h in $(printf '%s' "$1" | sed 's/../& /g'); do
    # shellcheck disable=SC2059 # the format is the byte, by design
    printf "\\$(printf '%03o' "0x$h")"
  done
}

# fetch_manifest TAG DIR: release.json and its signature into DIR, the
# signature checked where it can be, the version its tag's.
fetch_manifest() {
  base="https://github.com/$REPO/releases/download/$1"
  curl -fsSL -o "$2/release.json" "$base/release.json" ||
    die "$1 has no signed manifest (release.json); it predates this installer"
  curl -fsSL -o "$2/release.json.sig" "$base/release.json.sig" ||
    die "$1 has no signature for its manifest"
  compact="$(tr -d ' \n\t\r' < "$2/release.json")"
  case "$compact" in
    *"\"product\":\"daedalus-agent\",\"version\":\"${1#agent-v}\",\"tag\":\"$1\""*) ;;
    *) die "$1's manifest is not daedalus-agent ${1#agent-v}'s" ;;
  esac
  if command -v openssl >/dev/null 2>&1 &&
    hex2bin "302a300506032b6570032100$RELEASE_KEY" > "$2/key.der" &&
    openssl pkey -pubin -inform DER -in "$2/key.der" -noout 2>/dev/null; then
    { printf 'daedalus-agent release manifest v1\000'; cat "$2/release.json"; } > "$2/signed.bin"
    openssl pkeyutl -verify -pubin -inkey "$2/key.der" -keyform DER -rawin \
      -in "$2/signed.bin" -sigfile "$2/release.json.sig" >/dev/null 2>&1 ||
      die "$1's manifest does not verify against the release key"
    echo "  release.json: signature verified"
  elif [ "$os" = linux ]; then
    die "the signature on $1 could not be checked, so it was not installed"
  else
    echo "  release.json: this openssl cannot check ed25519; checking the hashes only"
  fi
}

# check_asset DIR FILE NAME: FILE is the manifest's NAME, by SHA-256.
check_asset() {
  want="$(tr -d ' \n\t\r' < "$1/release.json" |
    grep -o "\"name\":\"$3\",\"sha256\":\"[0-9a-f]\{64\}\"" |
    sed 's/.*"sha256":"\([0-9a-f]*\)"/\1/')"
  [ -n "$want" ] || die "the manifest names no $3"
  if command -v sha256sum >/dev/null 2>&1; then
    got="$(sha256sum "$2" | cut -d' ' -f1)"
  else
    got="$(shasum -a 256 "$2" | cut -d' ' -f1)"
  fi
  [ "$got" = "$want" ] || die "$3 does not match the release's manifest"
}

install_macos() {
  asset="daedalus-agent-universal-apple-darwin.app.zip"
  macos="$(sw_vers -productVersion)"
  [ "${macos%%.*}" -ge 13 ] || die "Daedalus Agent needs macOS 13 or newer; this Mac runs $macos"

  echo "looking up releases of $REPO"
  if [ -n "$VERSION" ]; then
    tag="agent-v$VERSION"
  else
    tag="$(agent_versions | head -n 1)"
    [ -n "$tag" ] || die "no agent-v* release of $REPO at $MIN_VERSION or newer yet"
    tag="agent-v$tag"
  fi
  base="https://github.com/$REPO/releases/download/$tag"
  echo "installing $tag"

  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  fetch_manifest "$tag" "$tmp"
  echo "  $asset"
  curl -fsSL -o "$tmp/app.zip" "$base/$asset"
  check_asset "$tmp" "$tmp/app.zip" "$asset"
  ditto -x -k "$tmp/app.zip" "$tmp/unpacked"
  app="$tmp/unpacked/Daedalus Agent.app"
  [ -d "$app" ] || die "$asset holds no Daedalus Agent.app"
  codesign --verify --deep --strict "$app" || die "the app's signature does not verify"

  # The app's own `install`: it copies this bundle into its place as root,
  # checks it, swaps it in, and starts both jobs (and moves an older
  # install's files out of the way). SUDO_USER names the user it serves.
  # shellcheck disable=SC2086 # empty, or flags checked above
  "$app/Contents/MacOS/daedalus-agent" install $REPLACE_OPERATOR $LINK_ARGS
  echo
  echo "installed $tag. Status: daedalus-agent status"
  echo "logs: /Library/Application Support/daedalus-agent/logs (the service), ~/Library/Logs/daedalus-agent (the menu bar app)"
  echo "nothing listens at home; your home hears from this Mac over its own connection"
  offer_pairing "/Library/Application Support/daedalus-agent/Daedalus Agent.app/Contents/MacOS/daedalus-agent"
}

# ── Linux ─────────────────────────────────────────────────────────────────

ROOT="/opt/daedalus-agent"
BIN="$ROOT/bin"
DATA="/var/lib/daedalus-agent"
# Here while our package comes, or goes (`uninstall`): one that was cut is known.
CUT="$DATA/adding-packages"
TAKING="$DATA/taking-packages.json"

# What a clean Ubuntu or Debian lacks, each with what it is for.
#   apps, in containers and without root (agent/src/node/checks/needs.rs says
#   the same words to a computer without them): podman and what gives it other
#   users' numbers, a network, names and an init process
APPS="podman uidmap slirp4netns passt aardvark-dns catatonit dbus-user-session"
#   models: what Lemonade and the programs it brings are linked against
MODELS="libdrm-amdgpu1 libgomp1 libatomic1 libvulkan1 unzip"
#   this script: the signature on a release, and the certificates of websites
TRUST="openssl ca-certificates"
#   a computer without swap: a part of its memory that holds more, compressed
ZRAM="systemd-zram-generator"
# A package of our own, made here and empty, that needs all of these. So apt
# knows what came for Daedalus and what the person asked for, and `uninstall`
# asks apt (agent/src/os/linux/packages.rs).
NEEDS="daedalus-agent-needs"

# unsupported WHY: nothing has been written yet when this is said.
unsupported() { die "$* Nothing was changed on this computer."; }

# of_system NAME: what the system says of itself. In a shell of its own: the
# file sets names that this script uses.
of_system() {
  # shellcheck disable=SC1091 # the system's own
  (. /etc/os-release 2>/dev/null && eval "echo \"\${$1:-}\"") || true
}

# supported: whether this is a computer to install on. Only looks.
supported() {
  ID="$(of_system ID)"
  VERSION_ID="$(of_system VERSION_ID)"
  system="$(of_system PRETTY_NAME)"
  : "${system:=another system}"
  # A container has the system's name but not a computer of its own.
  within="$(systemd-detect-virt --container 2>/dev/null || true)"
  if [ -e /.dockerenv ] || [ -e /run/.containerenv ]; then within="${within:-a container}"; fi
  case "$within" in
    "" | none) ;;
    wsl) unsupported "This is the Linux inside Windows (WSL), where Daedalus does not run apps yet. For models, install Daedalus for Windows." ;;
    *) unsupported "This is a container ($within), not a computer of its own. Install Daedalus on the computer it runs on." ;;
  esac
  [ "$ID" != nixos ] || unsupported "This is NixOS: Daedalus is part of its configuration there, not installed by this script."
  # A Debian without a number is its newest (testing).
  case "$ID" in
    ubuntu) oldest=24.04 ;;
    debian) oldest=13 ;;
    *) unsupported "Daedalus installs on Ubuntu 24.04 or newer and Debian 13 or newer. This computer has $system." ;;
  esac
  if [ -n "$VERSION_ID" ] &&
    [ "$(printf '%s\n%s\n' "$oldest" "$VERSION_ID" | sort -t. -k1,1n -k2,2n | head -n 1)" != "$oldest" ]; then
    unsupported "Daedalus needs $([ "$ID" = ubuntu ] && echo Ubuntu || echo Debian) $oldest or newer. This computer has $system."
  fi
  [ -d /run/systemd/system ] || unsupported "Daedalus needs systemd to start with the computer, and this computer does not run it."
  [ -e /sys/fs/cgroup/cgroup.controllers ] || unsupported "Daedalus needs cgroups v2 to run apps, and this computer started without them."
  case "$(uname -m)" in
    x86_64 | amd64) arch=x86_64 ;;
    aarch64 | arm64) arch=aarch64 ;;
    *) unsupported "Daedalus needs a 64-bit Intel, AMD or ARM processor. This computer has $(uname -m)." ;;
  esac
  # Root runs what is there, so nobody else may change it.
  for d in /opt "$ROOT" "$BIN"; do
    case "$(stat -Lc '%u %A' "$d" 2>/dev/null)" in
      "" | "0 d"????[!w]??[!w][xt]) ;;
      *) unsupported "$d must be a folder that only root can change and everybody can open. Put it right with: sudo chown root:root $d && sudo chmod 755 $d" ;;
    esac
  done
  for d in /usr /var; do
    free="$(df -Pk "$d" | awk 'NR == 2 { print $4 }')"
    [ "$free" -ge 1572864 ] || unsupported "Daedalus needs 1.5 GB of free disk to install. This computer has $((free / 1024)) MB free. Make room, and try again."
  done
}

# apt, waiting for whoever changes packages now. Its lists and downloads are in
# $tmp: the computer's own are neither needed nor touched. It takes nothing
# away, and a settings file that is there stays as it is.
apt() {
  DEBIAN_FRONTEND=noninteractive APT_LISTCHANGES_FRONTEND=none NEEDRESTART_MODE=l \
    apt-get -qq --no-remove --no-install-recommends -o DPkg::Lock::Timeout=600 -o Acquire::Retries=5 \
    -o Dir::State::lists="$tmp/lists" -o Dir::Cache::archives="$tmp/archives" \
    -o Acquire::GzipIndexes=true -o Acquire::Languages=none \
    -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold "$@" </dev/null
}

# no_swap: nothing here swaps, now or at the next start, but for what we made;
# and this Linux can compress. A person's own swap is left as it is.
no_swap() {
  case "$(dpkg-query -W -f='${Depends}' "$NEEDS" 2>/dev/null)" in *"$ZRAM"*) return 0 ;; esac
  [ "$(wc -l </proc/swaps)" -le 1 ] || return 1
  [ -z "$(systemctl list-unit-files --type=swap --no-legend 2>/dev/null)" ] || return 1
  # They chose how, or that it is not done.
  for theirs in /etc/systemd /run/systemd /usr/local/lib/systemd; do
    [ -z "$(ls -d "$theirs"/zram-generator.conf* 2>/dev/null)" ] || return 1
  done
  # Kubernetes does not start where something swaps.
  ! command -v kubelet >/dev/null 2>&1 || return 1
  modinfo zram >/dev/null 2>&1
}

# compress: the memory, from now on; at the next start it does it by itself.
compress() {
  case "$(needs)" in *"$ZRAM"*) ;; *) return 0 ;; esac
  ! grep -q "^/dev/zram0 " /proc/swaps || return 0
  if systemctl daemon-reload 2>/dev/null; then
    # Switched off since, in its settings.
    [ "$(systemctl show --property=LoadState --value dev-zram0.swap)" != not-found ] || return 0
  fi
  if ! systemctl start dev-zram0.swap 2>/dev/null; then
    echo "  memory is not compressed: this computer could not start it. Everything else goes on"
  fi
}

# needs: what our package needs on this computer, as dpkg writes it.
needs() {
  want="$APPS $MODELS $TRUST"
  if no_swap; then want="$want $ZRAM"; fi
  # What turns a graphics card into one that models can use.
  for card in /dev/dri/renderD*; do [ -e "$card" ] && want="$want mesa-vulkan-drivers" && break; done
  # The window, where somebody sits at the computer.
  if [ "$arch" = x86_64 ]; then
    for desk in /usr/share/xsessions/*.desktop /usr/share/wayland-sessions/*.desktop; do
      [ -e "$desk" ] && want="$want libwebkit2gtk-4.1-0 libayatana-appindicator3-1" && break
    done
  fi
  echo "$want" | sed 's/ /, /g'
}

# plan_packages: our package in $tmp and what apt would do with it: add $new,
# update $newer. All are nothing where all of it is there.
plan_packages() {
  new=""
  newer=""
  fix=""
  want="$(needs)"
  was="$(dpkg-query -W -f='${db:Status-Status} ${Depends}' "$NEEDS" 2>/dev/null)" || true
  cut=""
  if [ -e "$CUT" ] || [ -e "$TAKING" ]; then cut=1; fi
  if [ "$was" = "installed $want" ] && [ -z "$cut" ]; then return 0; fi
  echo "asking $system for what apps and models need; if it is updating itself, this waits for it"
  mkdir -p "$tmp/lists" "$tmp/archives" "$tmp/$NEEDS/DEBIAN"
  if [ -n "$cut" ]; then
    echo "finishing what Daedalus left half done"
    fix=--fix-broken
    apt check >/dev/null 2>&1 || true
    DEBIAN_FRONTEND=noninteractive dpkg --force-confdef --force-confold --configure -a </dev/null >&2 || true
    # One whose files were going apt takes for installed: off with it, to come anew.
    half="$(dpkg-query -W -f='${db:Status-Want} ${db:Status-Status} ${binary:Package}\n' | sed -n 's/^deinstall half-installed //p')"
    # shellcheck disable=SC2086 # names
    [ -z "$half" ] || dpkg --remove $half </dev/null >&2 || true
  elif ! apt check >&2 || ! dpkg --audit >&2 || [ -n "$(dpkg --audit)" ]; then
    unsupported "This computer cannot add programs now; the reason is above. Daedalus does not repair your programs: put that right, and run this again."
  fi
  apt update >&2 || true
  version="$(dpkg-query -W -f='${Version}' "$NEEDS" 2>/dev/null)" || true
  cat >"$tmp/$NEEDS/DEBIAN/control" <<END
Package: $NEEDS
Version: $((${version:-0} + 1))
Architecture: all
Maintainer: $REPO
Depends: $want
Description: What Daedalus needs of this system
 Made by its installer. "daedalus-agent uninstall" takes it away again.
END
  dpkg-deb --root-owner-group --build "$tmp/$NEEDS" "$tmp/$NEEDS.deb" >/dev/null
  # shellcheck disable=SC2086 # nothing, or one word
  if ! apt -s $fix install "$tmp/$NEEDS.deb" >"$tmp/plan" 2>/dev/null; then
    # Once more, with every word of it.
    apt -o quiet=0 -s $fix install "$tmp/$NEEDS.deb" >&2 || true
    die "$system cannot give what apps and models need; what it says is above. Is this computer online? Nothing was added to it."
  fi
  new="$(sed -n "/^Inst $NEEDS /d;s/^Inst \([^ ]*\) (.*/\1/p" "$tmp/plan")"
  newer="$(sed -n "/^Inst $NEEDS /d;s/^Inst \([^ ]*\) \[.*/\1/p" "$tmp/plan")"
}

# add_packages: what `plan_packages` said.
add_packages() {
  mkdir -p "$DATA"
  : >"$CUT"
  sync "$CUT"
  # shellcheck disable=SC2086 # nothing, or one word
  if ! apt -y $fix install "$tmp/$NEEDS.deb" >&2; then
    # Half there, the next install finishes it; else there is nothing to finish.
    [ -n "$(dpkg --audit)" ] || rm -f "$CUT"
    die "$system could not add what apps and models need; what it says is above. Put that right, and run this again."
  fi
  rm -f "$CUT"
}

# keep FILE: its new text (stdin) in place of the old, whole or not at all.
keep() {
  cat >"$1.new"
  sync "$1.new"
  mv -f "$1.new" "$1"
}

# same FILE NAME: FILE is there and is the manifest's NAME.
same() { [ -x "$1" ] && (check_asset "$tmp" "$1" "$2") 2>/dev/null; }

# put NAME FILE: the release's NAME as FILE, checked before it is there. Not by
# way of FILE.new: the agent's own updater may be writing that.
put() {
  echo "  $1"
  curl -fsSL -o "$tmp/$1" "$base/$1"
  check_asset "$tmp" "$tmp/$1" "$1"
  cp "$tmp/$1" "$2.download"
  chmod 755 "$2.download"
  sync "$2.download"
  mv -f "$2.download" "$2"
}

# names: those of stdin, below each other's in say_what.
names() { tr '\n' ' ' | fold -s -w 76 | sed 's/^/                      /'; echo; }

# say_what: everything this puts on the computer.
say_what() {
  who="${SUDO_USER:-}"
  echo
  echo "Daedalus puts this on the computer:"
  echo "  Daedalus itself     $ROOT, and the command daedalus-agent"
  echo "  its service         starts with the computer, as root: it updates itself, reads how the disks"
  echo "                      are and, when you allow apps or models, sets them up"
  if [ -n "$who" ] && [ "$who" != root ]; then
    printf '  %-18s  %s\n' "a part for $who" "Claude Code from anywhere, as $who; it runs while $who is signed out too"
  fi
  echo "  its settings        $DATA"
  if [ -n "$new" ]; then
    echo "  from $([ "$ID" = ubuntu ] && echo Ubuntu || echo Debian)         $(echo "$new" | wc -l) packages that apps and models need:"
    echo "$new" | names
  fi
  if [ -n "$newer" ]; then
    echo "                      and a newer version of what these need, $(echo "$newer" | wc -l) that are here:"
    echo "$newer" | names
  fi
  case "$want" in
    *"$ZRAM"*) echo "This computer has no swap, so Daedalus lets it compress what lies unused in its memory." ;;
  esac
  echo "When you allow apps, it also makes an account for them that is not root and that nobody"
  echo "can sign in to, uru-apps, and keeps them in /var/lib/uru-apps. When you allow"
  echo "models, it puts Lemonade in $ROOT/lemonade and its models in /var/lib/lemonade."
  echo "Lemonade answers this computer on port 13305 and, in a home with a server, your network too"
  echo "where no firewall stops it."
  echo "Nothing is changed in the firewall. All of it goes again with: sudo daedalus-agent uninstall"
  echo
}

install_linux() {
  supported
  asset="daedalus-agent-${arch}-unknown-linux-musl"
  # The app links WebKitGTK against glibc and is built for x86_64 only;
  # aarch64 machines run without one.
  tray_asset=""
  [ "$arch" = x86_64 ] && tray_asset="daedalus-agent-tray-x86_64-unknown-linux-gnu"

  echo "looking up releases of $REPO for $arch"
  if [ -n "$VERSION" ]; then
    tag="agent-v$VERSION"
    has_asset "$tag" "$asset" || die "$tag has no Linux build for $arch ($asset)"
  else
    versions="$(agent_versions)"
    [ -n "$versions" ] || die "no agent-v* release of $REPO at $MIN_VERSION or newer yet"
    tag=""
    for v in $versions; do
      if has_asset "agent-v$v" "$asset"; then tag="agent-v$v"; break; fi
    done
    [ -n "$tag" ] || die "no Linux release yet: no agent-v* release of $REPO carries $asset"
  fi
  base="https://github.com/$REPO/releases/download/$tag"

  # Where the disk is, and not memory; and where apt's own user gets in.
  tmp="$(mktemp -d /var/tmp/daedalus.XXXXXX)"
  trap 'rm -rf "$tmp"' EXIT
  trap 'exit 1' HUP INT TERM
  chmod 755 "$tmp"
  plan_packages
  if [ -e "$tmp/$NEEDS.deb" ] || ! [ -e "$BIN/daedalus-agent" ]; then
    say_what
    # (In a subshell: a failed redirection on a special builtin ends dash.)
    if (true </dev/tty) 2>/dev/null; then
      printf 'Enter to go on, Ctrl+C to stop: ' >/dev/tty
      IFS= read -r _ </dev/tty || true
    fi
  fi
  echo "installing $tag"
  [ ! -e "$tmp/$NEEDS.deb" ] || add_packages
  compress
  # Whatever stops it from here on, the packages are there and nothing says so.
  trap 'rm -rf "$tmp"; [ -e "$BIN/daedalus-agent" ] || echo "Daedalus is not installed, but the packages it needs are. Run this again, or take them away with: sudo apt-get --purge autoremove $NEEDS" >&2' EXIT
  fetch_manifest "$tag" "$tmp"
  # Folders others use too, for `uninstall` to take away if nobody does.
  folders=""
  for d in /opt /usr/local/bin; do
    [ -d "$d" ] || folders="$folders${folders:+,}\"$d\""
  done
  if [ -n "$folders" ] && ! [ -e "$DATA/made.json" ]; then
    mkdir -p "$DATA"
    echo "[$folders]" | keep "$DATA/made.json"
  fi
  mkdir -p "$BIN"
  # Nothing is stopped: a program that runs stays whole while another takes
  # its name, and `install` starts the new one.
  if same "$BIN/daedalus-agent" "$asset"; then
    echo "  $asset is here already"
  else
    put "$asset" "$BIN/daedalus-agent"
  fi
  if [ -n "$tray_asset" ] && grep -q "\"$tray_asset\"" "$tmp/release.json" &&
    ! same "$BIN/daedalus-agent-tray" "$tray_asset"; then
    put "$tray_asset" "$BIN/daedalus-agent-tray"
  fi
  # A `daedalus-agent status` from any terminal.
  mkdir -p /usr/local/bin
  [ "$(readlink /usr/local/bin/daedalus-agent)" = "$BIN/daedalus-agent" ] ||
    ln -sf "$BIN/daedalus-agent" /usr/local/bin/daedalus-agent
  chmod 755 "$ROOT" "$BIN"

  # shellcheck disable=SC2086 # LINK_ARGS is flag/value pairs checked above
  "$BIN/daedalus-agent" install $LINK_ARGS
  echo
  echo "installed $tag. Status: daedalus-agent status"
  echo "logs: $DATA/logs (the service), ~/.local/state/daedalus-agent (the session and the app)"
  echo "nothing listens at home; your home hears from this computer over its own connection"
  offer_pairing "$BIN/daedalus-agent"
}

case "$(uname -s)" in
  Darwin) os=macos ;;
  Linux) os=linux ;;
  *) die "this installer is for macOS and Linux; Windows uses install.ps1" ;;
esac
[ -z "$REPLACE_OPERATOR" ] || [ "$os" = macos ] || die "--replace-operator is for a Mac"
if [ "$(id -u)" != 0 ]; then
  [ "$os" = macos ] && die "run it with sudo: the service and the launchd jobs need root"
  die "run it with sudo: the service and its systemd units need root"
fi
# A Mac pairs from 0.41.0 on: nothing older there.
[ "$os" = macos ] && MIN_VERSION="0.41.0"
if [ -n "$VERSION" ] && ! at_least "$VERSION"; then
  die "agent $VERSION is older than $MIN_VERSION, the oldest this installer puts on a $os machine"
fi

if [ "$os" = macos ]; then install_macos; else install_linux; fi
