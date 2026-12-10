#!/usr/bin/env bash
# Export one native symbolic replay fixture into a new directory and replay
# it in a fresh process. Run one rung at a time inside the host's memory cgroup.
#
# Rungs: kvs-small kvs-medium kvs-large kvs-2tx-KEYS kvs-3tx-KEYS tcommit-MANAGERS
#        emergency-f1..f4 emergency-full emergency-local-1..3 emergency-ordinary-1..2
#        ewd998-NODES
# Environment:
#   PY         Optional Python with dd==0.6.0 for a CUDD reference replay
#   REPLAY_EXPORTER  export_replay binary (default target/release/examples/export_replay)
#   REPLAY     replay binary (default target/release/examples/replay)
#   RING       ewd998_ring binary (default target/release/examples/ewd998_ring)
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
replay=$(realpath "${REPLAY:-$root/target/release/examples/replay}")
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
ring_nodes=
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
        ring_nodes=${rung#ewd998-}
        ;;
    *) echo "unknown rung $rung" >&2; exit 2 ;;
esac
[[ ${SKIP_ENGINE_CHECK:-0} == 1 ]] && options+=(--skip-engine-check)

module=$(realpath "$module")
config=$(realpath "$config")
if [[ -n $ring_nodes ]]; then
    ring=$(realpath "${RING:-$root/target/release/examples/ewd998_ring}")
    capture=("$ring" "$module" --modules "$config" --nodes "$ring_nodes" --replay-fixture "${options[@]}")
else
    exporter=$(realpath "${REPLAY_EXPORTER:-$root/target/release/examples/export_replay}")
    capture=("$exporter" "$module" "$config" "${options[@]}")
fi
replay_cmd=("$replay" fixture.json --follow)
if [[ -n ${PY:-} ]]; then
    py=$(realpath -s "$(command -v "$PY")")
    replay_cmd=("$py" "$root/scripts/perf/scale/replay_reference.py" fixture.json --follow)
fi

cd "$output"
LC_ALL=C /usr/bin/time -f '%e %M' -o capture-time-and-rss \
    "${capture[@]}" > capture.json
LC_ALL=C /usr/bin/time -f '%e %M' -o export-time-and-rss \
    "$replay" capture.json --record fixture.json > export.json
rm capture.json
LC_ALL=C /usr/bin/time -f '%e %M' -o replay-time-and-rss \
    "${replay_cmd[@]}" > replay.json
python3 - "$rung" <<'PYTHON'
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
