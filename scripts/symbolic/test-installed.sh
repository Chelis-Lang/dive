#!/usr/bin/env bash
# Exercise a release binary outside the checkout with an empty environment.
set -euo pipefail
dive=$(realpath "${1:?expected installed dive executable}")
repo_root=$(cd "$(dirname "$0")/../.." && pwd)
if [[ -e "${dive%/*}/libexec/dive-symbolic" || -L "${dive%/*}/libexec/dive-symbolic" ]]; then
    echo "symbolic smoke needs an installation without the companion worker" >&2
    exit 1
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
cat > Receipts.tla <<'TLA'
---- MODULE Receipts ----
CONSTANT IDs
VARIABLE got
TypeInvariant == got \subseteq IDs
Init == got = {}
Next == \/ \E i \in IDs \ got : got' = got \cup {i}
        \/ UNCHANGED got
Empty == got = {}
====
TLA
cat > Receipts.cfg <<'CFG'
CONSTANT IDs = {red, green, blue}
INIT Init
NEXT Next
INVARIANT TypeInvariant
CFG
run() { env -i PATH=/nonexistent "$dive" check Receipts.tla --strategy symbolic --output json "$@"; }
run --write-predicate closed.json > fresh
jq -e '.verdict=="success" and .distinct==8 and .generated==21 and .depth==4' fresh >/dev/null
run --workers 4 > parallel
jq -e '.verdict=="success" and .distinct==8 and .generated==21 and .depth==4' parallel >/dev/null
env -i PATH=/nonexistent "$dive" check Receipts.tla --strategy compiled --workers 2 > compiled.json
jq -e '.verdict=="success" and .distinct==8 and .generated==21 and .depth==4' compiled.json >/dev/null
env -i PATH=/nonexistent "$dive" check Receipts.tla --strategy symbolic-path --path-bound 2 > bounded
jq -e '.verdict=="bounded-safe" and .model_proved==false and .completed_bounds[0].admitted_states==7' bounded >/dev/null
run --verify-predicate closed.json --time-limit 10s > proof
jq -e '.proof=="inductive-safety" and (has("distinct")|not)' proof >/dev/null
cp Receipts.cfg OnlyEmpty.cfg
echo 'INVARIANT Empty' >> OnlyEmpty.cfg
rc=0; run --refine-domains --recheck Receipts.tla Receipts.cfg --recheck Receipts.tla OnlyEmpty.cfg > edit-session || rc=$?
test "$rc" = 1
jq -se 'length==3 and .[0].distinct==8 and .[1].reused and .[1].generated==21 and .[2].trace_validated and .[2].ending.name=="Empty" and (.[2].reused|not)' edit-session >/dev/null
rc=0; run --config OnlyEmpty.cfg --recheck Receipts.tla OnlyEmpty.cfg --trace Keep.json > saved-traces || rc=$?
test "$rc" = 1
jq -se 'length==2 and .[0].trace_file=="Keep.json" and (.[1]|has("trace_file")|not) and .[1].trace.ending.name=="Empty"' saved-traces >/dev/null
cp Receipts.cfg before.cfg
rc=0; run --recheck Receipts.tla Receipts.cfg --trace Receipts.cfg >/dev/null 2>&1 || rc=$?
test "$rc" = 2
cmp before.cfg Receipts.cfg
echo 'INVARIANT Empty' >> Receipts.cfg
rc=0; run --max-memory 1g > false-row || rc=$?
test "$rc" = 1
jq -e '.trace_validated and .depth==2 and .ending.name=="Empty"' false-row >/dev/null
cat > Machines.tla <<'TLA'
---- MODULE Machines ----
CONSTANT Ids
VARIABLE mode
TypeInvariant == mode \in [Ids -> {"off","on"}]
Init == mode = [i \in Ids |-> "off"]
Next == \E i \in Ids : mode' = [mode EXCEPT ![i] = "on"]
AllOff == \A i \in Ids : mode[i] = "off"
====
TLA
cat > Machines.cfg <<'CFG'
CONSTANT Ids = {a,b}
INIT Init NEXT Next INVARIANT TypeInvariant
CFG
occupancy() { env -i PATH=/nonexistent "$dive" check Machines.tla --strategy occupancy --output json "$@"; }
occupancy --time-limit 10s --write-predicate support.json > population
jq -e '.verdict=="success" and .distinct==4 and .generated==9 and .depth==3 and .occupancies==3' population >/dev/null
occupancy --verify-predicate support.json > verified-support
jq -e '.proof=="inductive-safety" and .failed_obligation==null and (has("distinct")|not)' verified-support >/dev/null
echo 'INVARIANT AllOff' >> Machines.cfg
rc=0; occupancy --verify-predicate support.json > unproved-support || rc=$?
test "$rc" = 2
jq -e '.proof=="inconclusive" and .failed_obligation=="AllOff" and (has("trace")|not)' unproved-support >/dev/null
rc=0; occupancy --trace population-trace.json > population-bad || rc=$?
test "$rc" = 1
jq -e '.trace_validated and .depth==2 and .ending.name=="AllOff" and .trace_file=="population-trace.json"' population-bad >/dev/null

cat > Bounded.tla <<'TLA'
---- MODULE Bounded ----
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x + 1
InDomain == x < 2
Nonnegative == x >= 0
====
TLA
cat > Bounded.cfg <<'CFG'
INIT Init
NEXT Next
CONSTRAINT InDomain
INVARIANT Nonnegative
CHECK_DEADLOCK FALSE
CFG
env -i PATH=/nonexistent "$dive" check Bounded.tla --strategy finite-induction \
    --write-predicate finite.json > induction
jq -e '.proof=="inductive-safety" and (has("distinct")|not)' induction >/dev/null
test -s finite.json

# Imported action edits, damaged receipts and a different trust key all go
# through the installed CLI. Every transferred candidate must still prove Init
# and the selected invariant on the currently bound source.
cat > Steps.tla <<'TLA'
---- MODULE Steps ----
VARIABLE x
TypeInvariant == x \in {0,1,2}
Init == x = 0
Next == \/ /\ x = 0 /\ x' = 1
        \/ /\ x = 1 /\ x' = 0
Safe == x # 2
====
TLA
cat > Imported.tla <<'TLA'
---- MODULE Imported ----
EXTENDS Steps
====
TLA
printf '%s\n' 'INIT Init' 'NEXT Next' 'INVARIANT Safe' > Imported.cfg
proof() {
    env -i PATH=/nonexistent DIVE_SYMBOLIC_PROOF_KEY="$DIVE_SYMBOLIC_PROOF_KEY" \
        "$dive" check Imported.tla --config Imported.cfg --strategy symbolic --property-proof Safe "$@"
}
(umask 077 && head -c 32 /dev/urandom > proof.key)
export DIVE_SYMBOLIC_PROOF_KEY="$PWD/proof.key"
proof --write-predicate proven.json > established
jq -e '.closure_receipt.actions | length == 2' proven.json >/dev/null
chmod 0700 proof.key
proof --verify-predicate proven.json | jq -e '.proof=="inductive-safety" and .reused_obligations==0' >/dev/null
chmod 0400 proof.key
proof --verify-predicate proven.json | jq -e '.reused_obligations == 2' >/dev/null
jq '.closure_receipt.mac="bad"' proven.json > damaged.json
proof --verify-predicate damaged.json | jq -e '.proof=="inductive-safety" and .reused_obligations==0' >/dev/null
(umask 077 && head -c 32 /dev/urandom > other.key)
DIVE_SYMBOLIC_PROOF_KEY="$PWD/other.key" proof --verify-predicate proven.json |
    jq -e '.proof=="inductive-safety" and .reused_obligations==0' >/dev/null
# The changed step reaches x=2. Neither the authentic subset nor a tampered
# predicate can certify it. A fresh run independently replays the new trace.
sed "s/x' = 0/x' = 2/" Steps.tla > edited.tla
mv edited.tla Steps.tla
rc=0; proof --verify-predicate proven.json > partial || rc=$?
test "$rc" = 2
jq -e '.proof=="inconclusive" and .failed_obligation=="Next closure"' partial >/dev/null
rc=0; proof > broken || rc=$?
test "$rc" = 1
jq -e '.trace_validated and .depth==3 and .ending.name=="Safe"' broken >/dev/null
# Auto checks the entire CFG, including obligations that finite safety refuses.
auto() { env -i PATH=/nonexistent "$dive" check "$@" --strategy auto --output json; }
auto Machines.tla --time-limit 10s > auto-population || test "$?" = 1
jq -e '.strategy=="occupancy" and .ending.name=="AllOff" and .trace_validated' auto-population >/dev/null
auto Receipts.tla > auto-receipts || test "$?" = 1
jq -e '.strategy=="symbolic" and .ending.name=="Empty" and .trace_validated' auto-receipts >/dev/null
cp before.cfg Temporal.cfg
sed '$d' Receipts.tla > edited.tla
printf '%s\n' 'EventuallyEmpty == []<>(got = {})' '====' >> edited.tla
mv edited.tla Receipts.tla
echo 'PROPERTY EventuallyEmpty' >> Temporal.cfg
rc=0; auto Receipts.tla --config Temporal.cfg >auto-temporal || rc=$?
test "$rc" != 0
jq -e '.verdict=="liveness-violation" and .counterexample.validation=="valid"' auto-temporal >/dev/null
auto Machines.tla --config Machines.cfg --max-states 1 >auto-limit || test "$?" != 0
jq -e '.verdict=="stopped" or .verdict=="resource-limit"' auto-limit >/dev/null
rc=0; auto Receipts.tla --strategy compiled >auto-duplicate 2>&1 || rc=$?
test "$rc" = 2

# KVS Medium exercises both budget stops beyond the tiny smoke models.
cp "$repo_root/crates/dive-api/tests/fixtures/symbolic-kvs/"{MCKVS,KeyValueStore}.tla .
cat > MCKVS.cfg <<'CFG'
CONSTANTS
    Key = {k1,k2,k3}
    Val = {v1,v2,v3}
    TxId = {t1,t2}
    NoVal = NoVal
SYMMETRY TxIdSymmetric
SPECIFICATION Spec
INVARIANTS TypeInvariant TxLifecycle
CFG
rc=0
env -i PATH=/nonexistent "$dive" check MCKVS.tla --strategy symbolic --max-memory 1m > limited || rc=$?
test "$rc" = 4
jq -e '.verdict=="stopped" and .reason=="memory exhausted" and (has("distinct")|not)' limited >/dev/null
rc=0; auto MCKVS.tla --time-limit 1ms >auto-stop || rc=$?
test "$rc" = 4
jq -e '.verdict=="stopped" and .reason=="time limit" and (has("distinct")|not)' auto-stop >/dev/null

# A failed or malformed hypothesis and an ordinary fresh search share one bound
# source. Each successful result stages its own proved replacement.
printf '%s\n' '{"broken":true}' > malformed.json
rc=0; proof --verify-predicate malformed.json --write-predicate repaired.json > broken-repair || rc=$?
test "$rc" = 1
test ! -e repaired.json
jq -e '.trace_validated and .depth==3' broken-repair >/dev/null
sed "s/x' = 2/x' = 0/" Steps.tla > edited.tla
mv edited.tla Steps.tla
proof --verify-predicate malformed.json --write-predicate repaired.json |
    jq -e '.proof=="inductive-safety" and .closure_sweeps>0' >/dev/null
proof --verify-predicate repaired.json --write-predicate rechecked.json |
    jq -e '.proof=="inductive-safety" and .closure_sweeps==0' >/dev/null
proof --verify-predicate rechecked.json | jq -e '.proof=="inductive-safety"' >/dev/null
