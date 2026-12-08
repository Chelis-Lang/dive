#!/usr/bin/env bash
# Fetch the Recomp-Verify benchmark sources the differential tests read, into
# $DIVE_CACHE_DIR. Every file is checked against its pinned SHA-256 on each
# use, so a partial or damaged cache is repaired; nothing is downloaded once
# the cache is complete. Standard output carries only the directory, and only
# after every file has verified. Any download or digest failure exits nonzero.
set -euo pipefail
commit=0cbd95f0002af10f70f25c87638e8f2673229f2e
cache=${DIVE_CACHE_DIR:-$HOME/.cache/dive}/recomp-verify/$commit

matches() { [[ -f $2 && $(sha256sum <"$2" | cut -d' ' -f1) == "$1" ]]; }

fetch_all() {
    local digest file path
    while read -r digest file; do
        path=$cache/$file
        matches "$digest" "$path" && continue
        mkdir -p "$(dirname "$path")"
        rm -f "$path" "$path.part"
        curl --retry 3 --retry-all-errors -fLsS \
            "https://raw.githubusercontent.com/cmu-soda/recomp-verify/$commit/benchmarks/tla/$file" -o "$path.part" ||
            { echo "fetch-recomp-inputs: download failed: $file" >&2; return 1; }
        matches "$digest" "$path.part" ||
            { echo "fetch-recomp-inputs: digest mismatch: $file" >&2; rm -f "$path.part"; return 1; }
        mv "$path.part" "$path"
    done
}

# Nothing inside the loop may write to this script's standard output.
fetch_all >&2 <<'PINS'
91d0a91cf1c83255c486cc5d50fd9f5ca5966dc96e293bba4599bfeee41eeb83 client_server_ae/2-4-2/client_server_ae.tla
57782959ca6e9d9a576aa5dac95004b7784cebb543904bc68ed320ce28b5a3f2 client_server_ae/2-4-2/client_server_ae.cfg
4ae1f4e971b57b25db8733860c7e55da82c97ce6aa9fdce1942c48f5d746e81d learning_switch_i4/4-3/learning_switch_i4.tla
57782959ca6e9d9a576aa5dac95004b7784cebb543904bc68ed320ce28b5a3f2 learning_switch_i4/4-3/learning_switch_i4.cfg
773efb904d2b369eb1a61576781f4e6bf3840beff11828a75f026df7b6caf89c learning_switch_trans/3/learning_switch.tla
57782959ca6e9d9a576aa5dac95004b7784cebb543904bc68ed320ce28b5a3f2 learning_switch_trans/3/learning_switch.cfg
cf7a9fa627ce98e0081db3d86e993fab5df8b23d7c9c4adb41a3551d22ed4463 lockserv/20/lockserv.tla
68fc79e1013d3a184d6a75501b732f15cc96e167f436e2696231ad3a934b1361 lockserv/20/lockserv.cfg
ffcea6cb23ff339950253fe2253d76973108fd77c23ab0586c7aae38859cf7f2 lockserver/2-2/lockserver.tla
7f1b201aff42a6d76bd001a6c8957df2a6380e984fffcf475f951bd1e37f9308 lockserver/2-2/lockserver.cfg
f8a2f7c1ba9bac7d06734c3acba43c1ad8523e46cb7d4cae8d2cd0a41554d31b toy_mutex/2/ToyMutex.tla
68fc79e1013d3a184d6a75501b732f15cc96e167f436e2696231ad3a934b1361 toy_mutex/2/ToyMutex.cfg
fba2a25ac500f3b9a14cbefd1df72090f68997d881c9e0ea0adb2a79a5964961 two_phase_counter/9/TwoPhaseCounter.tla
7241e5516ee4aea7f0edf9dbf6d2e948269a970b24e75c01a9a9ce32be55bb3b two_phase_counter/9/TwoPhaseCounter.cfg
PINS
echo "$cache"
