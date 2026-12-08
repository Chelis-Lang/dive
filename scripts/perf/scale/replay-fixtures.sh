#!/usr/bin/env bash
# Export one symbolic replay fixture into a new directory and time the CUDD
# reference replay of it. Run one rung at a time inside the host's memory cgroup.
#
# Rungs: kvs-small kvs-medium kvs-large kvs-2tx-KEYS kvs-3tx-KEYS tcommit-MANAGERS
#        emergency-f1..f4 emergency-full emergency-local-1..3 emergency-ordinary-1..2
#        ewd998-NODES
# Environment:
#   PY         Python 3.11 with scripts/symbolic/requirements.txt (default target/symbolic-python/bin/python)
#   EXPORTER   symbolic_input binary (default target/release/examples/symbolic_input)
#   EXAMPLES   `specifications` directory of the pinned tlaplus/Examples checkout
#   EMERGENCY  `model` directory of the pinned FormalCellular/EmergencyCall checkout
#   MODULES    `modules` directory of the pinned CommunityModules checkout (ewd998 only)
#   SKIP_ENGINE_CHECK=1  bind once and take expected results from the fixture's own schedule
set -eu
if [[ $# -ne 2 ]]; then
    echo "usage: $0 RUNG NEW-RESULT-DIRECTORY" >&2
    exit 2
fi
rung=$1
root=$(cd "$(dirname "$0")/../../.." && pwd)
py=$(realpath -s "${PY:-$root/target/symbolic-python/bin/python}")
exporter=$(realpath "${EXPORTER:-$root/target/release/examples/symbolic_input}")
output=$(realpath -m "$2")
mkdir "$output"

keys() {
    local names=k1
    for ((i = 2; i <= $1; i++)); do names+=", k$i"; done
    echo "$names"
}

emergency_full() {
    printf 'INIT Init\nNEXT Next\nINVARIANTS TypeInvariant SetInvariant\n' > "$output/full.cfg"
    config=$output/full.cfg
}

emergency_edit() {
    local set=$1 first=$2 prefix=$3 count=$4 members
    members="\"$first\""
    for ((i = 2; i <= count + 1; i++)); do members+=", \"$prefix-test-$i\""; done
    module=$output/EmergencyCall_Model_auto.tla
    sed "s/^$set == {\"$first\"}\$/$set == {$members}/" "$EMERGENCY/EmergencyCall_Model_auto.tla" > "$module"
    if cmp -s "$module" "$EMERGENCY/EmergencyCall_Model_auto.tla"; then
        echo "the published $set literal was not found" >&2
        exit 1
    fi
    emergency_full
}

options=()
case $rung in
    kvs-small|kvs-medium|kvs-large)
        size=${rung#kvs-}
        module=$EXAMPLES/KeyValueStore/MCKVS.tla
        config=$EXAMPLES/KeyValueStore/MCKVSSafety${size^}.cfg
        ;;
    kvs-2tx-*|kvs-3tx-*)
        [[ $rung == kvs-2tx-* ]] && size=Medium || size=Large
        module=$EXAMPLES/KeyValueStore/MCKVS.tla
        config=$output/keys.cfg
        sed "s/k1, k2, k3/$(keys "${rung##*-}")/" "$EXAMPLES/KeyValueStore/MCKVSSafety$size.cfg" > "$config"
        grep -q "Key = {$(keys "${rung##*-}")}" "$config"
        ;;
    tcommit-*)
        module=$EXAMPLES/transaction_commit/TCommit.tla
        config=$output/TCommit.cfg
        managers=r1
        for ((i = 2; i <= ${rung#tcommit-}; i++)); do managers+=", r$i"; done
        sed "s/RM = {r1, r2, r3}/RM = {$managers}/" "$EXAMPLES/transaction_commit/TCommit.cfg" > "$config"
        grep -q "RM = {$managers}" "$config"
        options=(--type-invariant TCTypeOK)
        ;;
    emergency-f[1-4])
        module=$EMERGENCY/EmergencyCall_Model_auto.tla
        config=$EMERGENCY/config/${rung#emergency-}.cfg
        ;;
    emergency-full)
        module=$EMERGENCY/EmergencyCall_Model_auto.tla
        emergency_full
        ;;
    emergency-local-[1-3])
        emergency_edit LOCAL_EMERGENCY_NUMBER_CANDIDATES_SET 120 local "${rung##*-}"
        ;;
    emergency-ordinary-[1-2])
        emergency_edit NON_EMERGENCY_NUMBER_CANDIDATES_SET 224 ordinary "${rung##*-}"
        ;;
    ewd998-[2-5])
        module=$EXAMPLES/ewd998
        config=$MODULES
        options=(--ewd998-nodes "${rung#ewd998-}")
        ;;
    *) echo "unknown rung $rung" >&2; exit 2 ;;
esac
[[ ${SKIP_ENGINE_CHECK:-0} == 1 ]] && options+=(--skip-engine-check)

cd "$output"
LC_ALL=C /usr/bin/time -f '%e %M' -o export-time-and-rss \
    "$py" "$root/scripts/symbolic/export_replay.py" "$module" "$config" --exporter "$exporter" \
    "${options[@]}" --output fixture.json > export.json
LC_ALL=C /usr/bin/time -f '%e %M' -o replay-time-and-rss \
    "$py" "$root/scripts/symbolic/replay_reference.py" fixture.json > replay.json
"$py" - "$rung" <<'PYTHON'
import json
import sys

export = json.load(open("export.json"))
replay = json.load(open("replay.json"))
wall, rss = open("replay-time-and-rss").read().split()
engine = export["engine"]
print(json.dumps(dict(
    rung=sys.argv[1], encoding=export["encoding"], variables=export["variables"], actions=export["actions"],
    partitions=export["partitions"], fixture_bytes=export["bytes"], fixture_nodes=export["nodes"],
    verdict=export["verdict"], distinct=export.get("distinct"), generated=export.get("generated"),
    depth=export["depth"], reachable_bdd_nodes=export.get("reachable_bdd_nodes"),
    engine_bind_seconds=engine["bind_seconds"], engine_check_seconds=engine.get("check_seconds"),
    engine_peak_rss_kib=engine.get("peak_rss_kib"),
    replay_matches=replay["matches_expected"], replay_load_seconds=replay["load_seconds"],
    replay_fixpoint_seconds=replay["fixpoint_seconds"], replay_count_seconds=replay["count_seconds"],
    replay_process_seconds=float(wall), replay_peak_rss_kib=int(rss),
)))
PYTHON
