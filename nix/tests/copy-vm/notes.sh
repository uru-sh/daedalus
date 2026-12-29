#!/bin/sh
# The app of copy-vm: a table in a Postgres of its own, opened to others once
# this version of it can be read. Version 1 has one shape of it, 2 and 3
# another; 3 stops after it changed it.
version=$(cat /notes/version)
ask() { psql -h /tmp -qAt -v ON_ERROR_STOP=1 -f "/notes/$1.sql" postgres; }

# Nobody else has these files: a lock on them is of a start that was killed.
rm -f /data/postmaster.pid
[ -s /data/PG_VERSION ] || initdb -D /data --no-locale -E UTF8 -A trust >/dev/null || exit 1
pg_ctl -D /data -s -w -l /tmp/log -o "-k /tmp -c listen_addresses=" start || exit 1
case $version in
1) ask first || { echo "these notes are of a newer version" && exit 1; } ;;
*) ask change || exit 1 ;;
esac
[ "$version" != 3 ] || { echo "it cannot start here" && exit 1; }
pg_ctl -D /data -s -w stop
exec postgres -D /data -k /tmp -c 'listen_addresses=*'
