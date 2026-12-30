# Commit one file of site/ that the controller alone writes: the root helper's
# `site-file` verb. There are two, and no third is taken:
#
#   nodes.json  the machines, rendered from the app's nodes table
#               (`nodes.write_file`, agent src/controller/api/)
#   homes.json  what lives on which computer (agent src/controller/homes.rs)
#
# The controller refuses this verb to `root.run`. No rebuild: what nix reads
# from them takes the next Apply, which also rebuilds when only nodes.json moved
# since the running generation (agent controller/apply_run.rs). What moves an app
# to or from this computer changes modules.json too.
#
# The payload is `{name, actor, summary, base, sha256, file}`: which file, the
# bytes, their digest, and `base`, the digest of the committed file they were
# made from (`absent` for no file). Everything happens under the rebuild
# lock every committer and rebuilder of the configuration repository holds,
# and the site lock, and in this order:
#
#   1. the checkout: a git work tree on a branch, no merge, rebase,
#      cherry-pick or index lock in progress, nothing staged or modified under
#      site/ but the file itself;
#   2. the file itself: clean, or this verb's own interrupted write (the
#      marker in $PREV_DIR names its digest), which is finished when it is
#      these bytes and put back when it is not; any other change is a hand
#      edit, and refused;
#   3. the base: HEAD's file is still the one these were made from, or the run
#      is refused `stale:` and the app reads both again. An interrupted write
#      had its base checked, and who finishes it may know its bytes alone;
#   4. the write: previous bytes kept, the new written and staged, and ONE
#      path committed (`git commit -- site/<name>`), whatever else the
#      index holds; HEAD's blob checked against the digest. A failure puts
#      the previous bytes back.
#
# Then the push is best-effort, in a unit of its own: who asked waits for this
# one to end, and a push can hang. The last word is `committed <commit>` or
# `unchanged` (`done`), or a refusal; agent controller/api/mod.rs
# `site_file_outcome` reads it.

set -euo pipefail

REQ_ID="$(run_id)" || exit 1
PAYLOAD="$(mktemp)"
NEW="$(mktemp)"
trap 'rm -f "$PAYLOAD" "$NEW"' EXIT
run_payload >"$PAYLOAD"
echo "site-file: run $REQ_ID"

digest() { sha256sum | cut -d' ' -f1; }

# --- the request ------------------------------------------------------------
INVALID="$(jq -r '
  if (.file | type) != "string" then "no file"
  elif (.sha256 | type) != "string" or (.sha256 | test("^[0-9a-f]{64}$") | not) then "no sha256"
  elif (.base | type) != "string" or (.base | test("^([0-9a-f]{64}|absent)$") | not) then "no base"
  elif (.name | IN("nodes.json", "homes.json")) | not then "no file this verb writes"
  elif (.actor | type) != "string" or (.actor | length) == 0 then "no actor"
  else "" end' "$PAYLOAD" 2>/dev/null || echo "not JSON")"
[ -z "$INVALID" ] || refuse "the request is not one: $INVALID"
NAME="$(jq -r .name "$PAYLOAD")"
jq -j '.file' "$PAYLOAD" >"$NEW"
SHA="$(jq -r .sha256 "$PAYLOAD")"
BASE="$(jq -r .base "$PAYLOAD")"
ACTOR="$(jq -r .actor "$PAYLOAD")"
SUMMARY="$(jq -r '.summary // "" | if . == "" then "update" else . end' "$PAYLOAD" | head -c 400)"
[ "$(digest <"$NEW")" = "$SHA" ] || refuse "the file is not the digest it was planned with"
# What the file holds is the controller's to check; here, that it is one.
case "$NAME" in
nodes.json)
  # Schema 1, the machines; schema 2 (Daedalus 1.0 wave 6.6.6), the same and
  # the model bindings.
  jq -e '(.nodes | type) == "array" and ((.schemaVersion == 1 and has("bindings") == false) or (.schemaVersion == 2 and (.bindings | type) == "object"))' "$NEW" >/dev/null 2>&1 ||
    refuse "the file is not a v1 or v2 nodes document"
  WAIT=1200 SITE_WAIT=120
  ;;
homes.json)
  jq -e '.version == 1 and (.rows | type) == "object"' "$NEW" >/dev/null 2>&1 ||
    refuse "the file is not a v1 table of homes"
  # A person or an order waits for the answer, and asks again.
  WAIT=5 SITE_WAIT=5
  ;;
esac

# The marker of a write this verb started and has not committed: the digest
# of the bytes it wrote. Operator-owned in $PREV_DIR, which no container
# reaches (host/site-lib.sh).
PENDING="$PREV_DIR/$NAME.pending"

exec 9>"$LOCKFILE"
flock -w "$WAIT" 9 || refuse "your home is being updated or rebuilt; try again when that is done"
site_lock "$SITE_WAIT" || refuse "another change to site/ is being written; try again in a moment"

# --- 1. the checkout --------------------------------------------------------
TOP="$(site_toplevel)"
[ -n "$TOP" ] || refuse "$SITE_DIR is not in a git work tree"
git_op "$TOP" symbolic-ref -q HEAD >/dev/null || refuse "the checkout's HEAD is detached"
GIT_DIR_ABS="$(git_op "$TOP" rev-parse --absolute-git-dir)"
for m in MERGE_HEAD CHERRY_PICK_HEAD REVERT_HEAD rebase-merge rebase-apply index.lock; do
  [ ! -e "$GIT_DIR_ABS/$m" ] || refuse "a git operation is in progress in the checkout ($m); nothing was written"
done
REL="$(git_op "$SITE_DIR" rev-parse --show-prefix)$NAME"
OTHER="$(git_op "$TOP" status --porcelain=v1 --untracked-files=no -- "$SITE_DIR" |
  cut -c4- | grep -vxF "$REL" | head -5 | tr '\n' ' ' || true)"
[ -z "$OTHER" ] || refuse "unexpected changes under site/ (${OTHER% }); commit or restore them first"

# --- 2. the file itself ----------------------------------------------------
if [ -n "$(git_op "$TOP" status --porcelain=v1 -- "$REL")" ]; then
  WORK=""
  [ ! -f "$SITE_DIR/$NAME" ] || WORK="$(read_as_operator "$SITE_DIR/$NAME" | digest)"
  MINE=""
  [ ! -f "$PENDING" ] || MINE="$(read_as_operator "$PENDING")"
  if [ -n "$MINE" ] && [ "$WORK" = "$MINE" ]; then
    if [ "$WORK" = "$SHA" ]; then
      echo "site-file: finishing an interrupted write of these bytes"
      RESUME=yes
    else
      echo "site-file: putting back an interrupted write of other bytes"
      site_restore "$NAME"
      as_operator rm -f -- "$PENDING"
      [ -z "$(git_op "$TOP" status --porcelain=v1 -- "$REL")" ] ||
        refuse "an interrupted write of site/$NAME could not be put back; restore it by hand"
    fi
  else
    refuse "site/$NAME has changes no writer committed (a hand edit?); commit or restore them first"
  fi
else
  as_operator rm -f -- "$PENDING"
fi

# --- 3. the base ------------------------------------------------------------
if git_op "$TOP" cat-file -e "HEAD:$REL" 2>/dev/null; then
  COMMITTED="$(git_op "$TOP" cat-file blob "HEAD:$REL" | digest)"
else
  COMMITTED=absent
fi
[ "${RESUME-}" = yes ] || [ "$COMMITTED" = "$BASE" ] ||
  refuse "stale: site/$NAME at HEAD is not the base this was made from"
if [ "$COMMITTED" = "$SHA" ] && [ "${RESUME-}" != yes ]; then
  verb_done unchanged
  exit 0
fi

# --- 4. the write -----------------------------------------------------------
if [ "${RESUME-}" != yes ]; then
  site_backup "$NAME" || refuse "could not keep the previous bytes of $NAME; nothing was written"
  printf '%s' "$SHA" | as_operator_fn op_publish "$PENDING" 0600 bytes ||
    refuse "could not mark the write; nothing was written"
  if ! site_put "$NAME" "$NEW"; then
    site_restore "$NAME"
    as_operator rm -f -- "$PENDING"
    refuse "could not write $NAME into $SITE_DIR; the previous bytes are back"
  fi
fi
undo() {
  site_restore "$NAME"
  as_operator rm -f -- "$PENDING"
}
if ! git_op "$TOP" add -- "$REL"; then
  undo
  exit 1
fi
if ! git_op "$TOP" -c "user.name=$(commit_name)" -c "user.email=$(commit_email)" \
  commit -q -m "${NAME%.json}: $SUMMARY" -m "Written by daedalus for $(commit_actor "$ACTOR")." -- "$REL"; then
  undo
  echo "site-file: git commit failed; the previous bytes are back" >&2
  exit 1
fi
COMMIT="$(git_op "$TOP" rev-parse HEAD)"
as_operator rm -f -- "$PENDING"
[ "$(git_op "$TOP" cat-file blob "HEAD:$REL" | digest)" = "$SHA" ] || {
  echo "site-file: $COMMIT does not hold the planned bytes; check it by hand" >&2
  exit 1
}

# --- the push ---------------------------------------------------------------
# With git_op's environment. Without the network the commit waits for the next push.
if git_op "$TOP" rev-parse --abbrev-ref --symbolic-full-name '@{upstream}' >/dev/null 2>&1; then
  systemd-run --quiet --collect --no-block \
    --description "Push site/$NAME" --property RuntimeMaxSec=60 \
    --uid "$OPERATOR_USER" --gid "$OPERATOR_GROUP" \
    --setenv HOME="$OPERATOR_HOME" --setenv PATH="$PATH" --setenv GIT_TERMINAL_PROMPT=0 \
    --setenv GIT_SSH_COMMAND="ssh -o BatchMode=yes" \
    "$GIT" -C "$TOP" push -q || echo "site-file: not pushed (the commit is local only)"
fi
verb_done "committed $COMMIT"
