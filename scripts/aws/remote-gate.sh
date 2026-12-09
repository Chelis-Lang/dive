#!/usr/bin/env bash
# Usage: DIVE_GATE_NODE=<instance-id> scripts/aws/remote-gate.sh <pushed-branch-or-sha> <fast|full>
#        DIVE_GATE_NODE=<instance-id> scripts/aws/remote-gate.sh <pushed-branch-or-sha> focused <crate>...
# Runs `cargo xtask gate --<mode>` for a revision already pushed to origin on the gate
# node started by scripts/aws/gate-node.sh. `focused` instead runs
# `cargo clippy -p <crate>... --all-targets -- -D warnings` and
# `cargo nextest run -p <crate>...`. The node runs up to three gates at once; a gate
# queued while every slot is busy waits for one. Prints the gate report (and the log
# tail on failure) and exits with the gate's status; rc 99 means the checkout failed.
# A finished result is cached on the node per revision, mode and crate list, so
# rerunning only reprints it. Push the branch first; a draft PR is fine. Label the
# report in PR bodies "fast gate (remote Linux node)" or "full gate (remote Linux node)".
set -u
: "${AWS_PROFILE:?set AWS_PROFILE}"; : "${DIVE_GATE_NODE:?set DIVE_GATE_NODE}"
export AWS_REGION=${AWS_REGION:-us-east-1} AWS_PAGER=""
I=$DIVE_GATE_NODE; REF=${1:?revision}; MODE=${2:?mode}; shift 2
case $MODE in
  fast|full) [ $# = 0 ] || { echo "$MODE takes no crate names"; exit 2; }; KEY=$MODE ;;
  focused)
    [ $# -gt 0 ] || { echo "focused needs at least one crate name"; exit 2; }
    for c in "$@"; do [[ $c =~ ^[A-Za-z0-9_-]+$ ]] || { echo "bad crate name: $c"; exit 2; }; done
    KEY=focused-$(IFS=,; echo "$*") ;;
  *) echo "mode must be fast, full or focused"; exit 2 ;;
esac
if [[ $REF =~ ^[0-9a-f]{40}$ ]]; then SHA=$REF; else
  SHA=$(git ls-remote https://github.com/jeffreykentjr/dive.git "refs/heads/$REF" | cut -f1)
  [ -n "$SHA" ] || { echo "branch $REF not found on origin; push it first"; exit 2; }
fi
R=/home/gate/reports/$SHA-$KEY
run() { # run a short command on the node and print its stdout
  local P ID st
  P=$(jq -nc --arg c "$1" '{commands:[$c],executionTimeout:["600"]}')
  ID=$(aws ssm send-command --instance-ids "$I" --document-name AWS-RunShellScript --parameters "$P" --query Command.CommandId --output text 2>/dev/null) || return 1
  for _ in $(seq 1 60); do st=$(aws ssm get-command-invocation --command-id "$ID" --instance-id "$I" --query Status --output text 2>/dev/null); case $st in Success|Failed|Cancelled|TimedOut) break;; esac; sleep 5; done
  aws ssm get-command-invocation --command-id "$ID" --instance-id "$I" --query StandardOutputContent --output text 2>/dev/null
}
until [ "$(run 'test -f /home/gate/SETUP_DONE && echo y')" = y ]; do echo "gate node still setting up"; sleep 120; done
if [ "$MODE" = focused ] && [ "$(run 'test -f /home/gate/slots.sh && echo y')" != y ]; then
  echo "node $I runs the single-lock gate script, which has no focused mode"; exit 2
fi
echo "remote gate $KEY for $SHA on $I"
printf -v GATE '%q ' /home/gate/gate.sh "$SHA" "$MODE" "$@"
UNIT=gate-$SHA-${KEY//,/_}
run "test -f $R.rc || systemd-run --unit=$UNIT --uid=gate --setenv=HOME=/home/gate --working-directory=/home/gate $GATE >/dev/null 2>&1; echo queued" >/dev/null
POLL=120; [ "$MODE" = focused ] && POLL=30
until rc=$(run "cat $R.rc 2>/dev/null") && [ -n "$rc" ]; do sleep "$POLL"; done
rc=$(echo "$rc" | tr -d '[:space:]')
run "head -c 20000 $R.md 2>/dev/null"
[ "$rc" = 0 ] || { echo "--- log tail"; run "grep -vE '^\s+PASS ' $R.log | tail -c 12000"; }
echo "remote gate rc=$rc"
exit "$rc"
