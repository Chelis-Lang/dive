#!/usr/bin/env bash
# Usage:
#   scripts/aws/remote-run.sh <instance> <ref> <name> [--timeout S] [--mem M] [--detach] -- <command...>
#   scripts/aws/remote-run.sh <instance> --wait <name>-<n>
#   scripts/aws/remote-run.sh <instance> --fetch <remote-path> [<local-path>]
#   scripts/aws/remote-run.sh <instance> --clean <name>
# Runs a command on a review node (scripts/aws/review-node.sh) as user `gate`, in the
# worktree ~/wt/<name> checked out at <ref>: a branch pushed to origin, a sha,
# origin/<branch> or pr/<number>. CARGO_TARGET_DIR is ~/targets/<name>, kept between
# calls with the same name, so a rerun rebuilds only what changed. Calls with one
# name take turns; different names run at once. The command is shell text, as with
# scripts/aws/ssm.sh, and runs under `timeout` (default 10800 s) in its own systemd
# unit capped at --mem (default 64G, no swap) with core dumps off. Its environment
# has DIVE_SYMBOLIC_PYTHON and PATH set to ~/symbolic-python (Python 3.11 with
# dd/CUDD), GH_TOKEN, and the cache ~/.cache/dive holding the oracle, the Examples
# corpus and the Recomp-Verify inputs.
# Full output goes to ~/logs/<name>-<n>.log. The script waits, then prints the exit
# code and the last 150 lines, and exits with the command's status: 124 is a timeout,
# 137 a kill (often --mem), 99 a failed checkout. --detach prints the run id and
# returns; --wait <id> resumes waiting. Interrupting the script leaves the run going.
# --fetch copies a file (a path relative to /home/gate, or absolute) back as
# gzip+base64 chunks under SSM's 24 KB output limit, to <local-path> (default: its
# base name). --clean removes the name's worktree and target.
set -u
: "${AWS_PROFILE:?set AWS_PROFILE}"
export AWS_REGION=${AWS_REGION:-us-east-1} AWS_PAGER=""
I=${1:?instance id}; shift
H=/home/gate

run() { # run a short shell command on the node as root and print its stdout
  local P ID st
  P=$(jq -nc --arg c "$1" '{commands:[$c],executionTimeout:["600"]}')
  ID=$(aws ssm send-command --instance-ids "$I" --document-name AWS-RunShellScript --parameters "$P" --query Command.CommandId --output text 2>/dev/null) || return 1
  for _ in $(seq 1 300); do
    sleep 2
    st=$(aws ssm get-command-invocation --command-id "$ID" --instance-id "$I" --query Status --output text 2>/dev/null)
    case $st in Success|Failed|Cancelled|TimedOut) break;; esac
  done
  aws ssm get-command-invocation --command-id "$ID" --instance-id "$I" --query StandardOutputContent --output text 2>/dev/null
}
valid_name() { [[ $1 =~ ^[A-Za-z0-9][A-Za-z0-9_.-]*$ ]] || { echo "bad name: $1" >&2; exit 2; }; }

wait_run() { # wait for run $1 (<name>-<n>), print its tail and exit with its status
  local id=$1 st rc
  [[ $id =~ ^[A-Za-z0-9][A-Za-z0-9_.-]*-[0-9]+$ ]] || { echo "bad run id: $id" >&2; exit 2; }
  while :; do
    st=$(run "cat $H/logs/$id.rc 2>/dev/null || systemctl is-active review-$id.service" | tr -d '[:space:]')
    case $st in
      ''|active|activating) sleep 20 ;;
      inactive|failed|unknown) echo "run $id ended without an exit code; see $H/logs/$id.log"; rc=98; break ;;
      *) rc=$st; break ;;
    esac
  done
  echo "--- last 150 lines of $H/logs/$id.log"
  run "tail -n 150 $H/logs/$id.log | tail -c 22000"
  echo "--- $id exit $rc"
  exit "$rc"
}

case ${1:-} in
  --wait) wait_run "${2:?run id}" ;;
  --clean)
    N=${2:?name}; valid_name "$N"
    run "runuser -u gate -- env HOME=$H flock -w 10 $H/locks/$N.lock sh -c 'flock $H/git.lock git -C $H/dive worktree remove --force $H/wt/$N 2>/dev/null; rm -rf $H/wt/$N $H/targets/$N; flock $H/git.lock git -C $H/dive worktree prune' && echo cleaned $N || echo '$N is busy or missing'"
    exit 0 ;;
  --fetch)
    SRC=${2:?remote path}; DEST=${3:-$(basename "$SRC")}
    [[ $SRC == /* ]] || SRC=$H/$SRC
    printf -v Q '%q' "$SRC"
    TMP=/tmp/fetch-$RANDOM$RANDOM.b64
    SIZE=$(run "gzip -c $Q 2>/dev/null | base64 -w0 > $TMP && test -s $TMP && stat -c %s $TMP" | tr -d '[:space:]')
    [[ $SIZE =~ ^[0-9]+$ ]] || { echo "cannot read $SRC on $I" >&2; run "rm -f $TMP" >/dev/null; exit 1; }
    CH=20000 OUT=$(mktemp)
    for ((off = 1; off <= SIZE; off += CH)); do
      run "tail -c +$off $TMP | head -c $CH" | tr -d '[:space:]' >> "$OUT"
    done
    run "rm -f $TMP" >/dev/null
    if [ "$(stat -c %s "$OUT")" = "$SIZE" ] && base64 -d "$OUT" | gunzip > "$DEST"; then
      rm -f "$OUT"; echo "fetched $SRC to $DEST"; exit 0
    fi
    rm -f "$OUT"; echo "fetch of $SRC was incomplete" >&2; exit 1 ;;
esac

REF=${1:?ref}; NAME=${2:?name}; shift 2
valid_name "$NAME"
[[ $REF =~ ^[A-Za-z0-9][A-Za-z0-9_./-]*$ ]] || { echo "bad ref: $REF" >&2; exit 2; }
TO=10800 MEM=64G DETACH=
while (($#)); do
  case $1 in
    --timeout) TO=$2; shift 2 ;;
    --mem) MEM=$2; shift 2 ;;
    --detach) DETACH=1; shift ;;
    --) shift; break ;;
    *) echo "unknown option: $1 (put the command after --)" >&2; exit 2 ;;
  esac
done
(($#)) || { echo "no command given after --" >&2; exit 2; }
[[ $TO =~ ^[1-9][0-9]*$ ]] || { echo "--timeout takes seconds" >&2; exit 2; }
[[ $MEM =~ ^[1-9][0-9]*[KMGT]?$ ]] || { echo "--mem takes a size such as 32G" >&2; exit 2; }

# Runs as `gate` in the run's unit: job <ref> <name> <n> <timeout>.
JOB=$(cat <<'JOB'
set -u
ulimit -c 0
source ~/.cargo/env
REF=$1 NAME=$2 N=$3 TO=$4
L=~/logs/$NAME-$N W=~/wt/$NAME
g() { flock ~/git.lock git "$@"; }
exec 8>~/locks/"$NAME".lock
echo "### $NAME-$N waiting for earlier runs of $NAME" > "$L.log"
flock 8
{
  g -C ~/dive fetch -q origin '+refs/heads/*:refs/remotes/origin/*' '+refs/pull/*/head:refs/remotes/pr/*'
  SHA=$(g -C ~/dive rev-parse -q --verify "origin/$REF^{commit}" || g -C ~/dive rev-parse -q --verify "$REF^{commit}")
  if [ -z "$SHA" ]; then false
  elif [ -d "$W" ]; then g -C "$W" checkout -q --force --detach "$SHA" && g -C "$W" clean -fdq
  else g -C ~/dive worktree prune && g -C ~/dive worktree add -q --detach "$W" "$SHA"
  fi
} >> "$L.log" 2>&1 || { echo "### checkout of $REF failed" >> "$L.log"; echo 99 > "$L.rc"; exit 0; }
cd "$W" || { echo 99 > "$L.rc"; exit 0; }
export CARGO_TARGET_DIR=~/targets/$NAME CARGO_INCREMENTAL=0 GH_TOKEN DIVE_SYMBOLIC_PYTHON=~/symbolic-python/bin/python
GH_TOKEN=$(cat ~/.gh-token); PATH=~/symbolic-python/bin:$PATH
echo "### $NAME-$N: $REF = $SHA, started $(date -u +%FT%TZ), timeout ${TO}s" >> "$L.log"
start=$(date +%s)
timeout --kill-after=60 "$TO" bash "$L.cmd" >> "$L.log" 2>&1 < /dev/null; rc=$?
echo "### $NAME-$N: exit $rc after $(( $(date +%s) - start ))s" >> "$L.log"
echo "$rc" > "$L.rc"
JOB
)
# Runs as root through SSM: start <ref> <name> <timeout> <mem> <command-b64> <job-b64>.
START=$(cat <<'START'
set -eu
REF=$1 NAME=$2 TO=$3 MEM=$4 H=/home/gate
test -f $H/SETUP_DONE || { echo not-ready; exit 0; }
as() { runuser -u gate -- env HOME=$H "$@"; }
as mkdir -p $H/logs $H/locks
N=$(as flock $H/locks/"$NAME".count.lock sh -c 'n=$(( $(cat "$1" 2>/dev/null || echo 0) + 1 )); echo $n > "$1"; echo $n' _ $H/locks/"$NAME".count)
echo "$5" | base64 -d | as tee $H/logs/"$NAME-$N".cmd > /dev/null
echo "$6" | base64 -d | as tee $H/logs/"$NAME-$N".job > /dev/null
systemd-run -q --unit=review-"$NAME-$N" --uid=gate --setenv=HOME=$H --working-directory=$H \
  -p LimitCORE=0 -p MemoryMax="$MEM" -p MemorySwapMax=0 bash $H/logs/"$NAME-$N".job "$REF" "$NAME" "$N" "$TO"
echo "started $NAME-$N"
START
)
B() { printf '%s\n' "$1" | base64 -w0; }
until OUT=$(run "echo $(B "$START") | base64 -d | bash -s -- $REF $NAME $TO $MEM $(B "$*") $(B "$JOB")") && [ "$OUT" != not-ready ]; do
  [ "$OUT" = not-ready ] || { echo "could not reach $I over SSM" >&2; exit 1; }
  echo "review node still setting up"; sleep 60
done
ID=${OUT#started }
[[ $OUT == started\ * ]] || { echo "start failed on $I: $OUT" >&2; exit 1; }
echo "run $ID on $I: $REF in ~/wt/$NAME; log $H/logs/$ID.log"
[ -z "$DETACH" ] || { echo "resume with: scripts/aws/remote-run.sh $I --wait $ID"; exit 0; }
echo "waiting; if interrupted, resume with: scripts/aws/remote-run.sh $I --wait $ID"
wait_run "$ID"
