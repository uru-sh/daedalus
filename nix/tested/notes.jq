# What is new in a version, made short, from what its publisher wrote on GitHub
# (`daedalus_pins::Notes`). In: the project's releases; $number: the version.
# Out: the notes, or nothing where the publisher has no such release.
#
# Nothing is written here: a line is the publisher's own, without its links,
# its author and its commit, and cut where it is long. What to know before an
# update is all there, and never cut.
def FEW: 4;
def LONG: 160;

def plain:
  gsub("!?\\[(?<t>[^\\]]*)\\]\\((?:[^()]|\\([^()]*\\))*\\)"; .t)
  | gsub("</?[a-zA-Z][^>]*>"; "") | gsub("\\*\\*|__|`"; "")
  | gsub("(?<a>^|[\\s(\"])[*_](?<t>[^*_\\s][^*_]*)[*_](?<b>$|[\\s).,:\"])"; "\(.a)\(.t)\(.b)")
  | gsub("\\\\(?<c>[_*#<>\\[\\]])"; .c)
  | sub("\\s+by @\\S+( in \\S+)?\\s*$"; "") | gsub("\\s*https?://\\S+"; "")
  # The commit, the numbers of what it closes.
  | until(. as $t | sub("[\\s,]*(-\\s*)?(\\(\\s*((fix|clos|resolv)\\w*\\s+)?#?[0-9a-f]*[0-9][0-9a-f]*([\\s,]+#?[0-9]+)*\\s*\\)|#[0-9]+)\\s*$"; ""; "i") == $t;
      sub("[\\s,]*(-\\s*)?(\\(\\s*((fix|clos|resolv)\\w*\\s+)?#?[0-9a-f]*[0-9][0-9a-f]*([\\s,]+#?[0-9]+)*\\s*\\)|#[0-9]+)\\s*$"; ""; "i"))
  | sub("^(\\([^)]*\\)|\\[[^\\]]*\\])\\s*(?=\\S)"; "")
  | sub("^(feat|fix|perf|security)(\\([^)]*\\))?!?:\\s*"; ""; "i")
  | sub("^[^\\p{L}\\p{N}\"'(~/-]+"; "") | gsub("\\s+"; " ") | sub("^ "; "") | sub(" $"; "")
  | (.[:1] | ascii_upcase) + .[1:];

# At the end of a sentence where that leaves enough of it, else of a word.
def short:
  if length <= LONG then . else
    . as $all
    | ([.[:LONG] | match("[.!?](?= )"; "g").offset + 1
        # Not in the middle of what is quoted.
        | select($all[:.] | [match("\""; "g")] | length % 2 == 0)] | last // 0) as $end
    | if $end >= 60 then .[:$end] else (.[:LONG] | sub("\\s+\\S*$"; "") | sub("[,;:]$"; "")) + "…" end
  end;

def breaks: test("breaking|incompatib|action required|before (you )?(upgrad|updat)|migration (needed|required)"; "i");
def aside: test("docker image|contributor|full changelog|^\\W*(install|download)|sponsor|checksum|dependenc|miscellaneous|documentation|translations?$"; "i");
def upkeep: test("^\\W*(chore|tests?|refactor|docs|ci|build|style|deps)(\\([^)]*\\))?:"; "i");

# The lines of a list, each whole, with the heading they stand under.
def lines:
  reduce (gsub("\r"; "") | gsub("<!--(.|\n)*?-->"; "") | split("\n")[]) as $l ({under: "", all: [], in: false};
    if $l | test("^#{1,6}\\s") then .under = ($l | sub("^#+\\s*"; "")) | .in = false
    elif $l | test("^ ?[-*+]\\s+\\S") then .all += [{under, text: ($l | sub("^ ?[-*+]\\s+"; ""))}] | .in = true
    # A line of its own list below it is detail.
    elif $l | test("^\\s+([-*+]|[0-9]+\\.)\\s") then .in = false
    elif .in and ($l | test("^\\s+\\S")) then .all[-1].text += " " + ($l | sub("^\\s+"; ""))
    # What a maker says of a break is often no list.
    elif (.under | breaks) and ($l | test("\\S")) then .all += [{under, text: $l}] | .in = false
    else .in = false end)
  | .all;

[.[] | select((.draft or .prerelease) | not)
  | select(.tag_name | test("(^|[^0-9.])" + ($number | gsub("[.]"; "[.]")) + "($|[^0-9.])"))]
| sort_by(.tag_name | length) | first // empty
| .html_url as $all | select($all | startswith("https://github.com/"))
| [.body // "" | lines[] | select((.under | aside) or (.text | upkeep) | not)
    | .before = ((.under | breaks) or (.text | breaks or test("^\\w+(\\([^)]*\\))?!:")))
    | .text |= plain | select(.text != "")] as $said
| [$said[] | select(.before | not).text] as $new
| {before: [$said[] | select(.before).text], new: [$new[:FEW][] | short], of: ($new | length), all: $all}
