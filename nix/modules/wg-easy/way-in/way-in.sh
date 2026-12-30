# way-in — see way-in.nix. The module sets, ahead of this body: WG_CONF (the
# VPN app's file), PORT, IFACE, KEEP (state on disk), RUN (state of this boot),
# VPN_UNIT, ENTRY_UNITS, SPARE_AFTER, REBOOT_AFTER, REBOOT_EVERY, DEFER_MAX,
# EVERY, LOCKFILE, MAIL_FROM, MAIL_TO, HOST, ADDRESS.
#
#   way-in                the loop (way-in.service)
#   way-in yield          the VPN app is starting: give it its port back
#   way-in hold MINUTES   no recovery restart for a while (at most 240)
#   way-in status         what it sees

now() { cut -d. -f1 /proc/uptime; }
say() { printf 'way-in: %s\n' "$*"; }
active() { [ "$(systemctl show -p ActiveState --value "$1" 2>/dev/null)" = active ]; }
spare_up() { ip link show "$IFACE" >/dev/null 2>&1; }
answered() { [ -n "$(ss -Hlun "sport = :$PORT")" ]; }

mail() {
  local subject=$1 body=$2
  [ -n "$MAIL_TO" ] || return 0
  printf 'From: %s\nTo: %s\nSubject: %s\n\n%s\n' "$MAIL_FROM" "$MAIL_TO" "$subject" "$body" |
    timeout 60 msmtp -- "$MAIL_TO" || say "the mail did not go out"
}

# The VPN app's keys and peers, kept off the disk its files are on: that disk
# can be unmounted just when this is needed. Its hooks are for its own
# container and stay out.
save() {
  [ -r "$WG_CONF" ] || return 0
  local new=$KEEP/wg.new
  (umask 077; grep -E '^(\[Interface\]|\[Peer\]|(PrivateKey|PublicKey|PresharedKey|ListenPort|AllowedIPs) *=)' "$WG_CONF" >"$new") || return 0
  grep -q '^PrivateKey' "$new" && grep -q '^\[Peer\]' "$new" || { rm -f "$new"; return 0; }
  if cmp -s "$new" "$KEEP/wg.conf"; then rm -f "$new"; else
    sed -n 's/^Address *= *\([0-9./]*\).*/\1/p' "$WG_CONF" | head -1 >"$KEEP/address"
    mv "$new" "$KEEP/wg.conf"
    say "kept the VPN's keys and devices"
  fi
}

spare() {
  [ -s "$KEEP/wg.conf" ] && [ -s "$KEEP/address" ] || { say "no VPN keys were kept, nothing to answer with"; return 1; }
  ip link add "$IFACE" type wireguard &&
    wg setconf "$IFACE" "$KEEP/wg.conf" &&
    ip address add "$(cat "$KEEP/address")" dev "$IFACE" &&
    ip link set "$IFACE" mtu 1420 up || { ip link del "$IFACE" 2>/dev/null || true; return 1; }
  say "the VPN app is gone: the system answers on port $PORT in its place"
}

held() {
  local until=0
  [ -r "$RUN/hold" ] && read -r until <"$RUN/hold"
  [ "$(now)" -lt "$until" ]
}

# A person or a rebuild at work: wait for them, but not for ever.
busy() {
  [ -n "$(ss -Htn state established "sport = :22")" ] && return 0
  [ -e "$LOCKFILE" ] && ! flock -n "$LOCKFILE" true && return 0
  return 1
}

restarted_lately() {
  local last=0
  [ -r "$KEEP/restarted" ] && read -r last <"$KEEP/restarted"
  [ $(($(date +%s) - last)) -lt "$REBOOT_EVERY" ]
}

loop() {
  local vpn_seen entry_seen told="" dns=-300 u t
  vpn_seen=$(now) entry_seen=$(now)
  while :; do
    t=$(now)
    save
    if [ -r "$RUN/yielded" ]; then vpn_seen=$t; rm -f "$RUN/yielded"; fi

    # 1. The VPN.
    if ! spare_up; then
      if answered; then vpn_seen=$t
      elif [ $((t - vpn_seen)) -ge "$SPARE_AFTER" ] && spare; then
        mail "$HOST: the VPN app is down, the spare way in is up" \
          "Connect the VPN as always, then: ssh $ADDRESS. Only the server itself answers, not the apps, until the VPN app is back."
      fi
    fi

    # 2. The home's public name, when what keeps it current was stopped.
    if [ $((t - dns)) -ge 300 ] && systemctl cat ddclient.timer >/dev/null 2>&1 && ! active ddclient.timer; then
      dns=$t
      systemctl start --no-block ddclient.service || true
    fi

    # 3. Every door the apps give is shut: start the server again, once.
    for u in $ENTRY_UNITS; do if active "$u"; then entry_seen=$t; told=""; fi; done
    if [ $((t - entry_seen)) -ge "$REBOOT_AFTER" ] && ! held; then
      if busy && [ $((t - entry_seen)) -lt "$DEFER_MAX" ]; then
        [ -n "$told" ] || say "everything is down, but somebody is at work: waiting"
        told=1
      elif restarted_lately; then
        [ "$told" = 2 ] || say "everything is down and a restart did not help: not trying again today"
        told=2
      else
        say "everything has been down for $(((t - entry_seen) / 60)) minutes: restarting the server"
        date +%s >"$KEEP/restarted"
        sync
        mail "$HOST: everything was down, restarting by itself" \
          "No app gave a way in for $(((t - entry_seen) / 60)) minutes. The server restarts now, once."
        systemctl reboot
        sleep 300
      fi
    fi
    sleep "$EVERY"
  done
}

mkdir -p "$RUN"
install -d -m 0700 "$KEEP"
case "${1:-}" in
"") loop ;;
yield)
  touch "$RUN/yielded"
  if spare_up; then ip link del "$IFACE"; say "the VPN app starts: gave it its port back"; fi
  ;;
hold)
  [[ "${2:-}" =~ ^[0-9]+$ ]] && [ "$2" -le 240 ] || { echo "way-in hold MINUTES, at most 240" >&2; exit 2; }
  echo $(($(now) + $2 * 60)) >"$RUN/hold"
  say "no recovery restart for $2 minutes"
  ;;
status)
  if spare_up; then say "VPN: the spare answers"; elif answered; then say "VPN: the app answers"; else say "VPN: nothing answers"; fi
  if [ -s "$KEEP/wg.conf" ]; then say "keys kept for $(grep -c '^\[Peer\]' "$KEEP/wg.conf") devices"; else say "no keys kept"; fi
  if active way-in.service; then say "watching"; else say "NOT watching"; fi
  ;;
*) echo "way-in [yield | hold MINUTES | status]" >&2; exit 2 ;;
esac
