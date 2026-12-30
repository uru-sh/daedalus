# once.sh TREE: the versions in nix/tested/list.json are written there and in
# no other file. One is a real fingerprint within a few lines of an image of the
# list, a fingerprint of the list anywhere, or its tag beside the image. Zeros
# stand for "any version" in examples and tests.
set -euo pipefail
cd "$1"
list=nix/tested/list.json
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

jq -r ".things[] | select(.from | startswith(\"https:\") | not) | [(.from | sub(\":[^:/]*$\"; \"\")), (.from | sub(\".*:\"; \"\"))] | @tsv" $list >"$work/images"
jq -r ".things[] | (., .before[]?) | .builds[].digest" $list >"$work/digests"
cut -f1 "$work/images" >"$work/repositories"
[ -s "$work/repositories" ] && [ -s "$work/digests" ]

grep -rIlF --exclude-dir=.git -f "$work/repositories" -f "$work/digests" . | sed 's|^\./||' \
  | { grep -vxF $list || :; } >"$work/files"
while read -r file; do
  awk -v list="$work" -v file="$file" '
    BEGIN {
      while ((getline line <(list "/images")) > 0) { split(line, a, "\t"); tag[a[1]] = a[2] }
      while ((getline line <(list "/digests")) > 0) known[line] = 1
    }
    # The name whole: not the start of a longer one.
    function names(s, r,  at, next_) {
      at = index(s, r); next_ = substr(s, at + length(r), 1)
      return at && next_ !~ /[a-z0-9\/_-]/
    }
    function said(n, why) { if (!(n in out)) { out[n] = 1; print file ":" n ": " why } }
    {
      rest = $0
      while (match(rest, /sha256:[0-9a-f]+/)) {
        d = substr(rest, RSTART, RLENGTH); rest = substr(rest, RSTART + RLENGTH)
        if (d in known) said(NR, "a fingerprint of the tested list")
        else if (length(d) == 71 && d !~ /^sha256:0000000000000000/) real[NR] = 1
      }
      text[NR] = $0
      for (r in tag) if (names($0, r)) {
        at[NR] = at[NR] " " r
        if (index($0, r ":" tag[r]) && !index($0, r ":" tag[r] "@sha256:0000000000000000")) said(NR, "the tested tag of " r)
      }
    }
    END {
      for (n in at) for (i = n - 4; i <= n + 4; i++) {
        # An image many build on has its own version for each: only the tested one is ours.
        own = at[n]; gsub(/ docker\.io\/library\/[^ ]*/, "", own)
        if (own != "" && i in real) said(i, "a version of" own)
        k = split(at[n], all, " ")
        for (j = 1; j <= k; j++) if ((i in text) && index(text[i], "\"" tag[all[j]] "\"")) said(i, "the tested tag of " all[j])
      }
    }
  ' "$file"
done <"$work/files" >"$work/found"

# The page of the documentation says how much an app downloads, in round numbers.
jq -r '.. | .before? // empty' website/src/data/two-computers.json \
  | sed -n 's/.*from \([0-9]*\) to \([0-9]*\) MB.*/\1 \2/p' >"$work/says"
# An app is all of its parts together.
jq -r --slurpfile l $list '.id as $id
  | [(.things // {}) | keys[] | if . == $id then . else "\($id)-\(.)" end | $l[0].things[.].builds // empty]
  | select(. != [])
  | ("linux-x64", "linux-arm64") as $on
  | [.[][$on].size] | select(all) | add / 1000000 | round' nix/modules/*/app.json | sort -n >"$work/sizes"
read -r from to <"$work/says" || { echo "website/src/data/two-computers.json: no sizes" >>"$work/found"; from=0 to=0; }
least=$(head -1 "$work/sizes") most=$(tail -1 "$work/sizes")
near() { [ $(($1 * 10)) -ge $(($2 * 9)) ] && [ $(($1 * 10)) -le $(($2 * 11)) ]; }
near "$from" "$least" && near "$to" "$most" \
  || echo "website/src/data/two-computers.json: says $from to $to MB, and the apps are $least to $most" >>"$work/found"

if [ -s "$work/found" ]; then
  cat "$work/found"
  echo "A version is written in $list alone: read it from there."
  exit 1
fi
