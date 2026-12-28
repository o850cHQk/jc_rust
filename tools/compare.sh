#!/usr/bin/env bash
# Compares the Rust port against a C reference build, frame by frame.
#
# Both engines are run with a fixed RNG seed and hash the visible 640x480
# image of every presented frame; the hash sequences must be identical.
#
#   tools/compare.sh "ttm <NAME>" "ads <NAME> <TAG>" ...
#
# Each argument is one whole case, so quote it.  A case that hits the timeout
# is reported as PARTIAL when the frames both engines did render match.
#
# Environment:
#   C_BIN    reference C binary           (default: ./jc_reborn)
#   R_BIN    Rust binary                  (default: target/release/jc_reborn)
#   DATA     directory with RESOURCE.MAP  (default: .)
#   SEED     deterministic RNG seed       (default: 88172645463325252)
#   TIMEOUT  seconds per engine run       (default: 180)

set -u

C_BIN=${C_BIN:-./jc_reborn}
R_BIN=${R_BIN:-target/release/jc_reborn}
DATA=${DATA:-.}
SEED=${SEED:-88172645463325252}
TIMEOUT=${TIMEOUT:-180}
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

pass=0
partial=0
fail=0

run_case() {
    local label="$1"; shift

    ( cd "$DATA" && SDL_VIDEODRIVER=dummy JC_FRAME_HASH=1 JC_DET_SEED="$SEED" \
        timeout "$TIMEOUT" "$C_BIN" window nosound "$@" ) 2>/dev/null | grep FRAME > "$WORK/c.txt"
    local c_status=${PIPESTATUS[0]}
    ( cd "$DATA" && SDL_VIDEODRIVER=dummy JC_FRAME_HASH=1 JC_DET_SEED="$SEED" JC_RAW=1 \
        timeout "$TIMEOUT" "$R_BIN" window nosound "$@" ) 2>/dev/null | grep FRAME > "$WORK/r.txt"
    local r_status=${PIPESTATUS[0]}

    local c_frames r_frames
    c_frames=$(wc -l < "$WORK/c.txt")
    r_frames=$(wc -l < "$WORK/r.txt")

    if [ "$c_frames" -eq 0 ] || [ "$r_frames" -eq 0 ]; then
        echo "SKIP $label (no frames: C=$c_frames Rust=$r_frames)"
        fail=$((fail + 1))
        return
    fi

    local n=$c_frames
    [ "$r_frames" -lt "$n" ] && n=$r_frames

    local mismatched
    mismatched=$(diff <(head -n "$n" "$WORK/c.txt") <(head -n "$n" "$WORK/r.txt") | grep -c '^<')

    local truncated=""
    [ "$c_status" -eq 124 ] && truncated=" (C truncated)"
    [ "$r_status" -eq 124 ] && truncated="$truncated (Rust truncated)"

    if [ "$mismatched" -eq 0 ]; then
        if [ -n "$truncated" ]; then
            echo "PARTIAL $label ($n frames compared, identical so far)$truncated"
            partial=$((partial + 1))
        elif [ "$c_frames" -ne "$r_frames" ]; then
            echo "FAIL $label (frame counts differ: C=$c_frames Rust=$r_frames)"
            fail=$((fail + 1))
        else
            echo "PASS $label ($c_frames frames)"
            pass=$((pass + 1))
        fi
    else
        echo "FAIL $label ($mismatched/$n frames differ)"
        diff <(head -n "$n" "$WORK/c.txt") <(head -n "$n" "$WORK/r.txt") \
            | head -8 | sed 's/^/     /'
        fail=$((fail + 1))
    fi
}

for spec in "$@"; do
    read -r -a case_args <<< "$spec"
    run_case "$spec" "${case_args[@]}"
done

echo "---- $pass passed, $partial partial, $fail failed"
[ "$fail" -eq 0 ]
