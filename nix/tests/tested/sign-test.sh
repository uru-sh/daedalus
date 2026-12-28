# sign.sh writes what the agent reads: the same bytes as $SIGNED, which the
# agent's own test opens (agent/src/node/tested/tests.rs). The keys are 32 times
# 1 and 32 times 2, and sign nothing else.
set -euo pipefail
for n in 1 2; do
  # An ed25519 key is 32 bytes after these sixteen.
  { printf '\x30\x2e\x02\x01\x00\x30\x05\x06\x03\x2b\x65\x70\x04\x22\x04\x20'
    for _ in {1..32}; do printf "\\x0$n"; done; } | openssl pkey -inform DER -out $n.pem
done
echo '{"format":1,"made":"x","until":"x","things":{"notes":{"version":"2","from":"ghcr.io/a/notes:2","builds":{}}}}' >one.json
SIGN_NOW=1780000000 bash "$SIGN" one.json out 1.pem 2.pem
cmp out "$SIGNED"
sed -i 's/"format":1/"format":2/' one.json
! bash "$SIGN" one.json out 1.pem 2>said && grep -q 'format 1' said
echo ok
