# once.sh on small trees made up here: what it lets be, and what it finds.
set -euo pipefail
die() { echo "FAIL: $*" >&2; exit 1; }
d() { printf "sha256:%s" "$(printf %s "$1" | sha256sum | cut -d' ' -f1)"; }
zeros=sha256:$(printf '0%.0s' {1..64})
mkdir -p tree/{nix/tested,nix/modules/notes,nix/modules/chat,website/src/data}
image() { echo "{\"from\":\"$1:$2\",\"builds\":{\"linux-x64\":{\"digest\":\"$(d "$2")\",\"size\":$4000000}},\"before\":[{\"from\":\"$1:0\",\"builds\":{$3}}]}"; }
echo "{\"things\":{\"notes\":$(image ghcr.io/a/notes 2.0.1 "\"linux-x64\":{\"digest\":\"$(d old)\"}" 61),\"chat\":$(image ghcr.io/b/chat v7 "" 699),\"notes-db\":$(image docker.io/library/db 9 "" 0),
  \"linux\":{\"from\":\"https://example.org/a.tar.xz\",\"builds\":{\"mac-arm64\":{\"digest\":\"$(d linux)\",\"size\":1}}}}}" >tree/nix/tested/list.json
for id in notes chat; do echo "{\"id\":\"$id\",\"things\":{\"$id\":{},\"more\":{}}}" >tree/nix/modules/$id/app.json; done
page() { echo "{\"steps\":[{\"before\":\"It is $1.\"}]}" >tree/website/src/data/two-computers.json; }
page 'from 60 to 700 MB'

finds() { ! bash "$ONCE" tree >said || die "not found: $1"; grep -q "$1" said || die "no word of $1: $(cat said)"; }
passes() { bash "$ONCE" tree >said || die "$1: $(cat said)"; }

printf '%s\n' "image = \"ghcr.io/a/notes:1.0@$zeros\"" 'repository: ghcr.io/a/notes' \
 >tree/fine
# Another image whose name only begins the same.
echo "ghcr.io/a/notes-plus:3@$(d plus)" >tree/longer
printf '{\n"repository": "ghcr.io/a/notes",\n"tag": "0.0.0",\n"digest": "%s"\n}\n' "$zeros" >tree/example.json
# Another image, further down in the same file.
printf '"repository": "ghcr.io/a/notes"\n\n\n\n\n\n\n"x@%s"\n' "$(d x)" >tree/far
# Another version of what everybody builds on.
echo "image = \"docker.io/library/db:8@$(d 8)\";" >tree/base
passes "what may be there"

try() { printf '%b\n' "$1" >tree/bad; finds "$2"; rm tree/bad; }
try "{\n\"repository\": \"ghcr.io/a/notes\",\n\"tag\": \"3\",\n\"digest\": \"$(d 3)\"\n}" 'bad:4: a version of ghcr.io/a/notes'
try "image = \"ghcr.io/b/chat:v8@$(d 8)\";" 'bad:1: a version of ghcr.io/b/chat'
try "x = $(d 2.0.1)" 'bad:1: a fingerprint'
try "x = $(d old)" 'bad:1: a fingerprint'
try 'podman pull ghcr.io/b/chat:v7' 'bad:1: the tested tag'
try 'podman pull docker.io/library/db:9' 'bad:1: the tested tag'
try '"repository": "ghcr.io/a/notes",\n"tag": "2.0.1"' 'bad:2: the tested tag'
page 'from 60 to 500 MB' && finds 'says 60 to 500 MB'
page 'big' && finds 'no sizes'
echo ok
